//! Root `FrizzyFoeGame` GDExtension node orchestrating world streaming, ferret physics, props, NPCs, vehicles, audio, and HUD.

use crate::debug::{
    BenchCameraPose, BottleneckReport, DebugOverlay, DebugOverlayMode, FrameSample,
    PerfBenchRunner, PerfBudgets, PerfCollector, PerfHistory, RingHistory, SubsystemTimings,
    WorldCounts, bytes_to_mib, classify_bottleneck,
};
use crate::game::activities::{
    ActivityNotificationKind, GOLDEN_TROPHY_COUNT, InteractableKind, RACE_COUNT, SECRET_SITE_COUNT,
    STUNT_RING_COUNT, TASK_COUNT,
};
use crate::game::audio::SFX_BUS_NAME;
use crate::game::gear_actions::{self, scale_chaos_points};
use crate::game::hud::{HUD_MAX_REMOTE_FRIENDS, HudRemoteFriend, MapNavAction};
use crate::game::input::{
    CaptureOutcome, ControllerFamily, ControllerGlyphStyle, ControllerPreset, GameAction,
    GamepadBinding, InputDeviceKind, InputManager, PadButton, TouchControlsMode, UiNavState,
};
use crate::game::manager::ToastMessage;
use crate::game::menus::{
    GameMenuController, LanLobbyEntry, MenuCommand, MenuReturnTarget, MultiplayerMenuSnapshot,
    MultiplayerRosterEntry, MultiplayerSessionStatus, PauseStatusInfo, should_start_on_main_menu,
};
use crate::game::music::MUSIC_BUS_NAME;
use crate::game::pa_system::PA_BUS_NAME;
use crate::game::prewarm::{
    PREWARM_CAM_OFFSET, PrewarmStepAction, ShaderPrewarmRig, classify_prewarm_step,
};
use crate::game::save::{
    GameSaveData, GearSaveData, PlayerSaveData, SAVE_SLOT_COUNT, SaveSlotId, SaveSlotSummary,
    current_timestamp_label, delete_slot_in_user_dir, list_save_slot_summaries,
    load_slot_from_user_dir, save_slot_to_user_dir, story_phase_display_label,
};
use crate::game::settings::{
    GameSettings, GraphicsQuality, WindowModeSetting, apply_audio_settings_to_server,
    apply_display_settings_to_server, apply_ui_scale_to_window, load_game_settings_from_user_dir,
    save_game_settings_to_user_dir,
};
use crate::game::story::{
    CameraBeatKind, ClimaxBeat, EPISODE_COUNT, EpisodeId, PaLineId, ShinyKind, StoryEvent,
    StoryPhase,
};
use crate::game::{
    AbilityWorldVfx, ActivityJournal, ActivityTracker, AudioBank, ChaosManager, ControlsMenu,
    ControlsMenuAction, ElevatorFloorPicker, ElevatorPickerAction, GraphicsQualityProfile,
    HudController, JournalAction, MusicController, PaSystem, SfxKind, StoryCliOpts, StoryRuntime,
    TouchControlsContext, TouchControlsOverlay, VfxShaderPalette, WardrobeAction, WardrobeOverlay,
    apply_graphics_quality_profile, compute_world_activities, mount_mobile_lifecycle_listener,
    take_mobile_lifecycle_events,
};
use crate::physics::people::studio::{
    PEOPLE_SHEET_FILENAMES, PEOPLE_STUDIO_FOV_DEG, PeopleStudioRig,
};
use crate::physics::people::animation::StoryActKind;
use crate::physics::props::{PropTetherResult, story_shiny_from_prop_kind};
use crate::physics::ragdoll_npc::{NpcOwner, PEOPLE_SHOWCASE_ANCHOR_XZ, StoryLocalId};
use crate::physics::tuning::{NPC_BITE_RADIUS_M, PROP_BITE_RADIUS_M, compute_npc_throw_vel};
use crate::physics::vehicles::{RailScheduleState, VehicleStepResult};
use crate::physics::vehicles::studio::{GAMEPLAY_FOV_DEG, STUDIO_FOV_DEG, VehicleStudioRig};
use crate::physics::vehicles::tricks::TrickInput;
use crate::physics::time_freeze::combine_world_time_scales;
use crate::physics::{
    CleaningBotPool, DeferredTimeStopQueue, DogAnimClip, NpcWorld, PersonKind, PropWorld,
    RoadVehicleKind, StrayDogController, VehicleWorld,
};
use crate::net::{
    DEFAULT_MP_PORT, EMPTY_GEAR_SLOT, ElevatorNetState, FerretNetSnapshot, FerretStateFlags,
    GEAR_SLOT_COUNT, GameplayNetEvent, MAX_PLAYERS, MultiplayerPrefs, MultiplayerSession,
    NetSessionEvent, PLAYER_COLOR_RGB, PlayerAppearance, PlayerId, SessionRole,
    StoryWorldNetSnapshot, clamp_color_idx, sanitize_player_name,
};
use crate::player::ferret::physics::{BiteTargetChoice, select_bite_target};
use crate::player::ferret::{FERRET_STUDIO_FOV_DEG, FerretStoryAnim, FerretStudioRig};
use crate::player::gear::{GearKind, GearSlot};
use crate::player::{
    CameraBeatRequest, DirectorMode, FerretAgent, OrbitCamera, RemoteFerretManager,
    RemoteFerretSample,
};
use crate::world::activity_nodes::ActivityWorld;
use crate::world::builders::megalopolis::{
    DOME_INTAKE_VENT_LOCAL_M, DOME_RING_ENTRY_LOCAL_M, DOME_VENT_AABS_LOCAL_M,
    LIGHTHOUSE_VENT_AABS_LOCAL_M,
};
use crate::world::builders::urban::MUSEUM_VENT_AABS_LOCAL_M;
use crate::world::builders::{GagKind, PropKind, local_to_world};
use crate::world::buildings::elevator_sim::ELEVATOR_CAB_CLEAR_H_M;
use crate::world::caves::geometry::{CaveGagKind, CaveGagSpec};
use crate::world::caves::registry::{SECRET_SITES, SecretSiteId};
use crate::world::grass_field::GrassField;
use crate::world::interiors::elevators::{
    ElevatorInteractOutcome, ElevatorInteractTarget, ElevatorRuntimeController, ElevatorSyncSample,
    format_elevator_prompt, should_carry_standing_ferret,
};
use crate::world::map::RailLoopId;
use crate::world::story_overlay::{
    Ep1LookoutPoints, Ep2PerfectionPoints, Ep3MuseumPoints, Ep4MegalopolisPoints,
    StoryWorldOverlay, WorldStorySyncSnapshot, biome_mood_from_u8, biome_mood_to_u8,
    episode_for_landmark,
};
use crate::world::climax_dome::CLIMAX_DOME_BOT_COUNT;
use crate::world::{
    self, ClimaxDomeController, IslandMap, LANDMARKS, LandmarkId, MAIN_HOARD_DEN_XZ_M,
    MainHoardDenController, MaterialPalette, MeshCache, UnderwaterController, WaterBodyKind,
    WorldStreamer,
};
use godot::classes::input::MouseMode;
use godot::classes::viewport::DebugDraw;
use godot::classes::{
    AudioEffectLowPassFilter, AudioServer, DisplayServer, Input, InputEvent, InputEventKey,
    InputEventMouseButton, InputEventMouseMotion, InputEventScreenDrag, InputEventScreenTouch,
    Node, Node3D, Os, PhysicsServer3D, RenderingServer,
};
use godot::global::{Key, MouseButton};
use godot::prelude::*;
use std::collections::HashMap;
use std::fmt::{Arguments, Write as _};
use std::sync::Arc;
use std::time::Instant;

const MS_PER_SEC_F32: f32 = 1000.0;
const SMOKE_HISTORY_CAP: usize = 256;
const LANDMARK_DISCOVER_RADIUS_M: f32 = 58.0;
const LANDMARK_DISCOVER_RADIUS_SQ_M: f32 = LANDMARK_DISCOVER_RADIUS_M * LANDMARK_DISCOVER_RADIUS_M;
const LANDMARK_BANNER_RADIUS_M: f32 = 140.0;
const LANDMARK_BANNER_OVERRIDE_RADIUS_M: f32 = 85.0;
const AMBIENT_STREAM_INTERVAL_SECS: f32 = 0.35;
const VEHICLE_RAM_RADIUS_M: f32 = 3.2;
const VEHICLE_RAM_COOLDOWN_SECS: f32 = 0.25;
const HARD_LANDING_SFX_SPEED_MPS: f32 = 10.0;
const FERRET_GAG_COOLDOWN_SECS: f32 = 0.22;
const TACKLE_RAGDOLL_SPEED_MPS: f32 = 9.0;
const TACKLE_SPRINT_SPEED_MPS: f32 = 12.4;
const TACKLE_RADIUS_M: f32 = 1.8;
const TACKLE_COOLDOWN_SECS: f32 = 0.35;
const PROP_CARRY_FWD_M: f32 = 1.1;
const PROP_CARRY_UP_M: f32 = 0.55;
const DISMOUNT_VEL_INHERIT: f32 = 0.65;
const DISMOUNT_UP_VEL_MPS: f32 = 6.5;
const DISMOUNT_SIDE_VEL_MPS: f32 = 4.0;
const WALL_CRASH_SHAKE_SCALE: f32 = 0.025;
const SPEED_LINES_MIN_MPS: f32 = 13.2;
const SPEED_LINES_MAX_MPS: f32 = 27.2;
const SPEED_LINES_BOOST_FLOOR: f32 = 0.45;
const WALL_CRASH_SHAKE_MIN: f32 = 0.20;
const WALL_CRASH_SHAKE_MAX: f32 = 0.65;
const BEACON_INTERACT_RADIUS_M: f32 = 5.5;
const TELEPORT_GROUND_OFFSET_Y_M: f32 = 0.85;
const TELEPORT_MIN_DRY_Y_M: f32 = world::SEA_LEVEL + 0.8;
const AIRTIME_WATER_CLEARANCE_M: f32 = 0.15;
const AIRTIME_RAGDOLL_CLEARANCE_M: f32 = 0.45;
const MAX_VEHICLE_STEP_DIST_M: f32 = 50.0;
const PROMPT_SCAN_INTERVAL_SECS: f32 = 1.0 / 12.0;
const FERRET_POS_SHADER_EPS_SQ_M: f32 = 1.0e-5;
const INITIAL_TIME_OF_DAY: f32 = 0.35;
const INITIAL_WIND_STRENGTH: f32 = 0.55;
const WIND_STRENGTH_SWAY_AMP: f32 = 0.14;
const WIND_STRENGTH_SWAY_FREQ: f64 = 0.37;
const WIND_DIR_DRIFT_FREQ: f64 = 0.05;
const INITIAL_CLOUD_SPEED: f32 = 1.0;
const INITIAL_WIND_DIR_X: f32 = 0.85;
const INITIAL_WIND_DIR_Y: f32 = 0.52;
const STORY_SHADER_EPS: f32 = 0.0001;
const DOG_REUNION_TRIGGER_RADIUS_M: f32 = 4.0;
const DOG_REUNION_TRIGGER_RADIUS_SQ_M: f32 =
    DOG_REUNION_TRIGGER_RADIUS_M * DOG_REUNION_TRIGGER_RADIUS_M;
const FOGHORN_SHAKE_AMOUNT: f32 = 0.18;
const FOGHORN_PUFF_DIR: Vector3 = Vector3::new(0.0, 0.25, 1.0);
const CLOCHE_FOV_PUNCH_DEG: f32 = 3.5;
const BEAT4_DRAWER_CHIME_PITCH: f32 = 0.18;
const BEAT4_DRAWER_CHIME_DB: f32 = -4.5;
const BEAT5_LAUNCH_FOV_PUNCH_DEG: f32 = 3.0;
const SOFT_LOOK_COOLDOWN_SECS: f32 = 4.5;
const SOFT_LOOK_PA_RADIUS_M: f32 = 28.0;
const SOFT_LOOK_PA_RADIUS_SQ_M: f32 = SOFT_LOOK_PA_RADIUS_M * SOFT_LOOK_PA_RADIUS_M;
const SOFT_LOOK_SHINY_RADIUS_M: f32 = 14.0;
const SOFT_LOOK_SHINY_RADIUS_SQ_M: f32 = SOFT_LOOK_SHINY_RADIUS_M * SOFT_LOOK_SHINY_RADIUS_M;
const DECIBEL_POP_SHAKE_AMOUNT: f32 = 0.30;
const MUSEUM_LOBBY_BOT_COUNT: usize = 2;
const MUSEUM_LOBBY_BOT_RADIUS_M: f32 = 10.0;
const MUSEUM_BOT_ACTIVATE_RADIUS_M: f32 = 65.0;
const MUSEUM_BOT_ACTIVATE_RADIUS_SQ_M: f32 =
    MUSEUM_BOT_ACTIVATE_RADIUS_M * MUSEUM_BOT_ACTIVATE_RADIUS_M;
const MUSEUM_BOUNDS_HALF_X_M: f32 = 15.0;
const MUSEUM_BOUNDS_MIN_Z_M: f32 = -16.5;
const MUSEUM_BOUNDS_MAX_Z_M: f32 = 14.5;
const MUSEUM_BOUNDS_MIN_Y_M: f32 = -1.0;
const MUSEUM_BOUNDS_MAX_Y_M: f32 = 12.5;
const EP4_SWITCH_TRIGGER_DIST_SQ_M: f32 = 6.25;
const EP4_SWITCH_TRIGGER_SPEED_MPS: f32 = 4.0;
const EP4_TURNSTILE_TRIGGER_DIST_SQ_M: f32 = 6.25;
const EP4_TURNSTILE_TRIGGER_SPEED_MPS: f32 = 4.0;
const PRECLIMAX_SPAWN_OFFSET_M: [f32; 3] = [-2.0, 0.85, 5.0];
const CLIMAX_INTAKE_SPAWN_OFFSET_M: [f32; 3] = [-3.0, 0.85, 2.5];
const DOME_BOT_ACTIVATE_RADIUS_M: f32 = 85.0;
const DOME_BOT_ACTIVATE_RADIUS_SQ_M: f32 =
    DOME_BOT_ACTIVATE_RADIUS_M * DOME_BOT_ACTIVATE_RADIUS_M;
const DOME_BOT_PATROL_RADIUS_M: f32 = 10.5;
const DOME_VENT_EXIT_RING_RADIUS_SQ_M: f32 = 16.0;
const DOME_GRATE_TRIGGER_RADIUS_SQ_M: f32 = 9.0;
const DOME_GRATE_TRIGGER_MIN_HEIGHT_M: f32 = 1.2;
const DOME_DESK_TRIGGER_RADIUS_SQ_M: f32 = 9.0;
const DOME_RAMP_TRIGGER_RADIUS_SQ_M: f32 = 9.0;
const DOME_RAMP_MIN_SPEED_MPS: f32 = 4.0;
const DOME_HANG_SPHERE_RADIUS_SQ_M: f32 = 16.0;
const DOME_HANG_MIN_HEIGHT_M: f32 = 0.55;
const DOME_CONSOLE_HIT_RADIUS_SQ_M: f32 = 6.25;
const DOME_CONSOLE_MIN_SPEED_MPS: f32 = 4.5;
const CLIMAX_SHATTER_SHAKE_AMOUNT: f32 = 0.65;
const TITLE_ORBIT_RADIUS_M: f32 = 18.0;
const TITLE_ORBIT_HEIGHT_M: f32 = 7.5;
const TITLE_ORBIT_LOOK_UP_M: f32 = 2.2;
const TITLE_ORBIT_SPEED_RAD_S: f32 = 0.11;
const DEBUG_DRAW_CYCLE: [(DebugDraw, &str); 4] = [
    (DebugDraw::DISABLED, "Disabled"),
    (DebugDraw::WIREFRAME, "Wireframe"),
    (DebugDraw::OVERDRAW, "Overdraw"),
    (DebugDraw::LIGHTING, "Lighting"),
];
const MP_MENU_SYNC_INTERVAL_SECS: f64 = 0.2;
const MP_HUD_SYNC_INTERVAL_SECS: f32 = 1.0 / 12.0;
const MP_DOOK_BROADCAST_COOLDOWN_SECS: f32 = 0.35;
const MP_DOOK_SFX_MAX_DIST_M: f32 = 60.0;
const MP_DOOK_SFX_MAX_DIST_SQ_M: f32 = MP_DOOK_SFX_MAX_DIST_M * MP_DOOK_SFX_MAX_DIST_M;
const MP_WARP_LATERAL_OFFSET_M: f32 = 1.2;
const MP_WARP_INTERIOR_OFFSET_M: f32 = 0.40;
const MP_CLOCK_SYNC_DRIFT_SECS: f64 = 0.25;
const MP_CLOCK_RATE_NUDGE_GAIN: f64 = 0.12;
const MP_CLOCK_MAX_RATE_NUDGE: f64 = 0.08;
const MP_ELEVATOR_SYNC_INTERVAL_SECS: f32 = 1.0 / 12.0;
const MP_ELEVATOR_HEARTBEAT_SECS: f32 = 0.5;
const MP_WORLD_STATE_SYNC_INTERVAL_SECS: f32 = 0.25;
const STORY_BARRIER_EP1_DOG_GATE: u8 = 1 << 0;
const STORY_BARRIER_EP2_SKATE: u8 = 1 << 1;
const STORY_BARRIER_EP2_CLOCHE: u8 = 1 << 2;
const STORY_BARRIER_EP3_VAULT: u8 = 1 << 3;
const STORY_BARRIER_EP3_PHOTO: u8 = 1 << 4;
const STORY_BARRIER_EP4_TURNSTILE: u8 = 1 << 5;
const STORY_BARRIER_EP4_ATRIUM: u8 = 1 << 6;
const STORY_BARRIER_EP4_TROPHY: u8 = 1 << 7;
const STORY_CLIMAX_DOME_SHUTTERS: u8 = 1 << 0;
const STORY_CLIMAX_VENT_DUMPED: u8 = 1 << 1;
const STORY_CLIMAX_DRAWER_OPEN: u8 = 1 << 2;
const STORY_CLIMAX_CONSOLE_SHATTERED: u8 = 1 << 3;
const STORY_CLIMAX_POSTGAME_DRESSING: u8 = 1 << 4;
const MP_SLIDE_MIN_SPEED_MPS: f32 = 6.4;
const MP_JETPACK_MIN_FUEL: f32 = 0.02;
const MP_GLIDER_MIN_FALL_MPS: f32 = -0.5;

struct ShaderGlobalNames {
    time_of_day: StringName,
    wind_strength: StringName,
    cloud_speed: StringName,
    wind_dir: StringName,
    ferret_pos: StringName,
    underwater_factor: StringName,
    biome_madness: StringName,
    dome_frost: StringName,
    story_celebration: StringName,
}

impl ShaderGlobalNames {
    fn new() -> Self {
        Self {
            time_of_day: StringName::from("g_time_of_day"),
            wind_strength: StringName::from("g_wind_strength"),
            cloud_speed: StringName::from("g_cloud_speed"),
            wind_dir: StringName::from("g_wind_dir"),
            ferret_pos: StringName::from("g_ferret_pos"),
            underwater_factor: StringName::from("g_underwater_factor"),
            biome_madness: StringName::from("g_biome_madness"),
            dome_frost: StringName::from("g_dome_frost"),
            story_celebration: StringName::from("g_story_celebration"),
        }
    }
}

/// Scripted input override used by headless verification scripts to drive real `step_simulation`.
#[derive(Debug, Clone, Copy, Default)]
struct DebugInputOverride {
    move_x: f32,
    move_z: f32,
    sprint: bool,
    jump_just: bool,
    jump_held: bool,
    crouch: bool,
    throttle: f32,
    steer: f32,
    handbrake: bool,
    trick_mode: bool,
    trick_input: TrickInput,
}

struct GameState {
    map: Arc<IslandMap>,
    shader_globals: ShaderGlobalNames,
    audio: Box<AudioBank>,
    chaos: ChaosManager,
    activities: ActivityTracker,
    activity_world: ActivityWorld,
    streamer: Box<WorldStreamer>,
    elevators: ElevatorRuntimeController,
    grass_field: GrassField,
    underwater: UnderwaterController,
    ferret: Box<FerretAgent>,
    camera: OrbitCamera,
    props: Box<PropWorld>,
    npcs: Box<NpcWorld>,
    stray_dog: StrayDogController,
    stray_dog_node: Option<Gd<Node3D>>,
    cleaning_bots: CleaningBotPool,
    vehicles: Box<VehicleWorld>,
    hud: Box<HudController>,
    activity_journal: Box<ActivityJournal>,
    wardrobe: Box<WardrobeOverlay>,
    controls_menu: Box<ControlsMenu>,
    menus: Box<GameMenuController>,
    settings: GameSettings,
    save_summaries: [SaveSlotSummary; SAVE_SLOT_COUNT],
    controls_return_target: Option<MenuReturnTarget>,
    physics_paused: bool,
    title_orbit_angle_rad: f32,
    title_orbit_anchor: Vector3,
    play_time_secs: f64,
    is_script_run: bool,
    is_headless_display: bool,
    was_window_focused: bool,
    debug_intercept_quit: bool,
    debug_quit_requested: bool,
    elevator_picker: ElevatorFloorPicker,
    active_elevator_picker_idx: Option<usize>,
    touch_controls: Box<TouchControlsOverlay>,
    input: Box<InputManager>,
    story: StoryRuntime,
    story_overlay: Box<StoryWorldOverlay>,
    main_hoard_den: MainHoardDenController,
    climax_dome: ClimaxDomeController,
    ep1_lookout_points: Ep1LookoutPoints,
    ep2_perfection_points: Ep2PerfectionPoints,
    ep3_museum_points: Ep3MuseumPoints,
    ep4_mega_points: Ep4MegalopolisPoints,
    was_in_museum_vent: bool,
    was_in_lighthouse_vent: bool,
    was_in_dome_vent: bool,
    ep3_lobby_bots_active: bool,
    dome_bots_active: bool,
    beat6_active: bool,
    beat6_orbit_entered: bool,
    soft_look_cooldown_secs: f32,
    last_ep1_dog_gate_open: bool,
    music: MusicController,
    pa_system: PaSystem,
    last_biome_madness: [f32; EPISODE_COUNT],
    last_dome_frost: f32,
    last_story_celebration: f32,
    ability_vfx: Box<AbilityWorldVfx>,
    time_stop_queue: DeferredTimeStopQueue,
    v_hold_secs: f32,
    v_hold_detonated: bool,
    ambient_stream_accum_secs: f32,
    vehicle_ram_cooldown_secs: f32,
    ferret_gag_cooldown_secs: f32,
    tackle_cooldown_secs: f32,
    prev_chaos_score: u64,
    prev_vehicle_pos: Option<Vector3>,
    last_rider_vel: Vector3,
    last_mounted_is_trick_ride: bool,
    last_trick_in_air: bool,
    last_trick_combo_count: u32,
    last_trick_hint: Option<&'static str>,
    queued_tailwhip: bool,
    debug_input: Option<DebugInputOverride>,
    debug_overlay: DebugOverlay,
    perf_collector: PerfCollector,
    perf_budgets: PerfBudgets,
    perf_history: Box<PerfHistory>,
    last_timings: SubsystemTimings,
    last_hud_render_ms: f32,
    last_sample: Option<FrameSample>,
    last_report: BottleneckReport,
    last_render_delta_secs: f32,
    frame_index: u64,
    elapsed_secs: f64,
    world_secs: f64,
    debug_draw_idx: usize,
    nearest_landmark: LandmarkId,
    active_landmark: Option<LandmarkId>,
    nearest_dist_m: f32,
    prompt_buf: String,
    has_prompt: bool,
    prompt_scan_accum_secs: f32,
    last_prompt_input_rev: u64,
    last_shader_ferret_pos: Option<Vector3>,
    prewarm_rig: Option<ShaderPrewarmRig>,
    prewarm_stats: Option<crate::game::prewarm::PrewarmClusterStats>,
    prewarm_last_compiles: u32,
    prewarm_frames: u32,
    prewarm_done: bool,
    smoke_mode: bool,
    smoke_frame: u32,
    smoke_physics_history: RingHistory<SMOKE_HISTORY_CAP>,
    smoke_worst_stream_ms: f32,
    bench_runner: Option<PerfBenchRunner>,
    bench_finished: bool,
    capture_dir: Option<String>,
    capture_vehicles_dir: Option<String>,
    vehicle_studio: Option<VehicleStudioRig>,
    capture_people_dir: Option<String>,
    capture_people_anim_dir: Option<String>,
    people_studio: Option<PeopleStudioRig>,
    capture_ferret_dir: Option<String>,
    ferret_studio: Option<FerretStudioRig>,
    capture_bmx_dir: Option<String>,
    capture_wardrobe_dir: Option<String>,
    capture_pack4_dir: Option<String>,
    capture_frame: u32,
    capture_render_frames: u32,
    capture_start_frames_drawn: u64,
    capture_shot: usize,
    pending_teleport: Option<LandmarkId>,
    pending_teleport_pos: Option<[f32; 3]>,
    active_cave_gags: HashMap<SecretSiteId, Vec<CaveGagSpec>>,
    #[allow(dead_code)]
    mats: Box<MaterialPalette>,
    #[allow(dead_code)]
    mesh_cache: Box<MeshCache>,
    multiplayer: Box<MultiplayerSession>,
    remote_ferrets: Box<RemoteFerretManager>,
    mp_prefs: MultiplayerPrefs,
    mp_events_scratch: Vec<NetSessionEvent>,
    mp_samples_scratch: Vec<RemoteFerretSample>,
    mp_hud_friends_scratch: Vec<HudRemoteFriend>,
    mp_peer_ids_scratch: Vec<PlayerId>,
    mp_ability_events_scratch: Vec<gear_actions::AbilityBroadcastEvent>,
    mp_elev_samples_scratch: Vec<ElevatorSyncSample>,
    mp_elev_net_scratch: Vec<ElevatorNetState>,
    mp_elev_last_sent: Vec<ElevatorNetState>,
    cam_exclude_rids_scratch: Vec<Rid>,
    last_synced_gear_mask: [u64; 3],
    mp_last_world_state_sent: Option<StoryWorldNetSnapshot>,
    mp_world_state_accum_secs: f32,
    mp_elev_sync_accum_secs: f32,
    mp_elev_heartbeat_secs: f32,
    mp_was_modal_open: bool,
    mp_dook_broadcast_timer: f32,
    mp_hud_dirty_accum_secs: f32,
    mp_last_menu_sync_secs: f64,
    mp_cached_max_players: u8,
    mp_cached_ping_ms: u16,
    mp_last_sprint: bool,
    mp_last_jump_held: bool,
    mp_clock_secs: f64,
    mp_world_clock_secs: f64,
    mp_world_clock_snap_pending: bool,
    mp_clock_drift_secs: f64,
}

fn write_fmt(buf: &mut String, args: Arguments<'_>) {
    if buf.write_fmt(args).is_err() {
        debug_assert!(false, "formatting into an in-memory String cannot fail");
    }
}

const V_HOLD_DETONATE_SECS: f32 = 0.38;
const GEAR_HOTKEY_COUNT: usize = 7;

const WARDROBE_CAPTURE_PREVIEW_SECS: f32 = 1.55;
const WARDROBE_CAPTURE_RENDER_FRAMES: u32 = 5;
const WARDROBE_CAPTURE_SHOTS: [(GearKind, &str); 24] = [
    (GearKind::SpaceHelmet, "01_space_helmet.png"),
    (GearKind::LaserVisor, "02_laser_visor.png"),
    (GearKind::MagnetPack, "03_magnet_pack.png"),
    (GearKind::SpringBoots, "04_spring_boots.png"),
    (GearKind::LeafBlower, "05_leaf_blower.png"),
    (GearKind::WizardHat, "06_wizard_hat.png"),
    (GearKind::ChronoGoggles, "07_chrono_goggles.png"),
    (GearKind::ChronoStopwatch, "08_chrono_stopwatch.png"),
    (GearKind::SplatienBlaster, "09_splatien_blaster.png"),
    (GearKind::ShrinkRayGoggles, "10_shrink_ray.png"),
    (GearKind::FerretzillaHood, "11_ferretzilla.png"),
    (GearKind::WormholeWand, "12_wormhole_wand.png"),
    (GearKind::MjolnirHammer, "13_mjolnir_hammer.png"),
    (GearKind::KatamariCone, "14_katamari_cone.png"),
    (GearKind::VendingMachinePack, "15_vending_machine.png"),
    (GearKind::CheckoutScanner, "16_checkout_scanner.png"),
    (GearKind::NanoNoodleHelmet, "17_nano_noodle.png"),
    (GearKind::TinfoilHat, "18_tinfoil_ufo.png"),
    (GearKind::SpaghettiMustache, "19_spaghetti_meatballs.png"),
    (GearKind::JumpPadDispenser, "20_jump_pad.png"),
    (GearKind::TubeManPack, "21_tube_man.png"),
    (GearKind::HardLightPaws, "22_hard_light_paws.png"),
    (GearKind::HeliumBalloonBunch, "23_helium_balloons.png"),
    (GearKind::CustardPiePlatter, "24_custard_pie.png"),
];
const PACK4_CAPTURE_SHOTS: [(GearKind, &str); 16] = [
    (GearKind::PinballBumperCrown, "01_pinball_bumper.png"),
    (GearKind::StormcloudBeanie, "02_stormcloud_beanie.png"),
    (GearKind::DominoTopHat, "03_domino_top_hat.png"),
    (GearKind::OrbitalDishBeanie, "04_orbital_dish.png"),
    (GearKind::ChopperBeanie, "05_chopper_beanie.png"),
    (GearKind::KaleidoscopeGoggles, "06_kaleidoscope_rings.png"),
    (GearKind::Cinema3DGlasses, "07_cinema_3d.png"),
    (GearKind::SudsFoamBeard, "08_suds_foam_beard.png"),
    (GearKind::SeesawPlankPack, "09_seesaw_plank.png"),
    (GearKind::ChromeToasterPack, "10_chrome_toaster.png"),
    (GearKind::ZiplineSpoolPack, "11_zipline_spool.png"),
    (GearKind::PaintballSentryPack, "12_paintball_sentry.png"),
    (GearKind::CoasterLoopSkates, "13_coaster_loop.png"),
    (GearKind::CircusStiltPaws, "14_circus_stilts.png"),
    (GearKind::WreckingBallCrane, "15_wrecking_ball.png"),
    (GearKind::ChaosSnowglobe, "16_chaos_snowglobe.png"),
];

#[derive(GodotClass)]
#[class(base = Node3D)]
pub struct FrizzyFoeGame {
    base: Base<Node3D>,
    state: Option<Box<GameState>>,
}

#[godot_api]
impl INode3D for FrizzyFoeGame {
    fn init(base: Base<Node3D>) -> Self {
        Self { base, state: None }
    }

    fn ready(&mut self) {
        let args = Os::singleton().get_cmdline_user_args();
        let mut smoke_mode = false;
        let mut bake_world = false;
        let mut capture_dir: Option<String> = None;
        let mut capture_vehicles_dir: Option<String> = None;
        let mut capture_people_dir: Option<String> = None;
        let mut capture_people_anim_dir: Option<String> = None;
        let mut capture_ferret_dir: Option<String> = None;
        let mut capture_bmx_dir: Option<String> = None;
        let mut capture_wardrobe_dir: Option<String> = None;
        let mut capture_pack4_dir: Option<String> = None;
        let mut bench_dir: Option<String> = None;
        let mut story_cli = StoryCliOpts::default();
        let mut cli_force_main_menu = false;
        let mut cli_skip_main_menu = false;
        let mut cli_host_port: Option<u16> = None;
        let mut cli_join_target: Option<String> = None;
        let mut cli_player_name: Option<String> = None;
        let mut is_script_run = false;
        let raw_args = Os::singleton().get_cmdline_args();
        for idx in 0..raw_args.len() {
            if let Some(arg) = raw_args.get(idx) {
                let s = arg.to_string();
                if s == "--script" || s == "-s" {
                    is_script_run = true;
                    break;
                }
            }
        }
        let mut i = 0;
        while i < args.len() {
            let Some(arg) = args.get(i) else {
                i += 1;
                continue;
            };
            let a = arg.to_string();
            if a == "--smoke-test" {
                smoke_mode = true;
            } else if a == "--bake-world" {
                bake_world = true;
            } else if a == "--capture-shots" {
                if let Some(d) = args.get(i + 1) {
                    capture_dir = Some(d.to_string());
                    i += 1;
                }
            } else if a == "--capture-vehicles" {
                if let Some(d) = args.get(i + 1) {
                    capture_vehicles_dir = Some(d.to_string());
                    i += 1;
                }
            } else if a == "--capture-people" {
                if let Some(d) = args.get(i + 1) {
                    capture_people_dir = Some(d.to_string());
                    i += 1;
                }
            } else if a == "--capture-people-anim" {
                if let Some(d) = args.get(i + 1) {
                    capture_people_anim_dir = Some(d.to_string());
                    i += 1;
                }
            } else if a == "--capture-ferret" {
                if let Some(d) = args.get(i + 1) {
                    capture_ferret_dir = Some(d.to_string());
                    i += 1;
                }
            } else if a == "--capture-bmx" {
                if let Some(d) = args.get(i + 1) {
                    capture_bmx_dir = Some(d.to_string());
                    i += 1;
                }
            } else if a == "--capture-wardrobe" {
                if let Some(d) = args.get(i + 1) {
                    capture_wardrobe_dir = Some(d.to_string());
                    i += 1;
                }
            } else if a == "--capture-pack4" {
                if let Some(d) = args.get(i + 1) {
                    capture_pack4_dir = Some(d.to_string());
                    i += 1;
                }
            } else if a == "--perf-bench" {
                if let Some(d) = args.get(i + 1) {
                    bench_dir = Some(d.to_string());
                    i += 1;
                }
            } else if a == "--story-stage" {
                if let Some(stage) = args.get(i + 1) {
                    story_cli.stage = Some(stage.to_string());
                    i += 1;
                } else {
                    godot_error!("--story-stage requires a stage id argument");
                }
            } else if a == "--story-reset" {
                story_cli.reset = true;
            } else if a == "--story-config" {
                if let Some(path) = args.get(i + 1) {
                    story_cli.config_path = Some(path.to_string());
                    i += 1;
                } else {
                    godot_error!("--story-config requires a resource path argument");
                }
            } else if a == "--skip-cinematics" {
                story_cli.skip_cinematics = true;
            } else if a == "--show-main-menu" {
                cli_force_main_menu = true;
            } else if a == "--skip-main-menu" {
                cli_skip_main_menu = true;
            } else if a == "--host" {
                if let Some(next_arg) = args.get(i + 1) {
                    let s = next_arg.to_string();
                    if let Ok(port) = s.parse::<u16>()
                        && port > 0
                    {
                        cli_host_port = Some(port);
                        i += 1;
                    } else if s.starts_with("--") {
                        cli_host_port = Some(DEFAULT_MP_PORT);
                    } else {
                        godot_warn!("--host port '{s}' invalid; using default {DEFAULT_MP_PORT}");
                        cli_host_port = Some(DEFAULT_MP_PORT);
                    }
                } else {
                    cli_host_port = Some(DEFAULT_MP_PORT);
                }
            } else if a == "--join" {
                if let Some(target) = args.get(i + 1) {
                    cli_join_target = Some(target.to_string());
                    i += 1;
                } else {
                    godot_error!("--join requires an address or join code argument");
                }
            } else if a == "--player-name" {
                if let Some(name) = args.get(i + 1) {
                    cli_player_name = Some(name.to_string());
                    i += 1;
                } else {
                    godot_error!("--player-name requires a name argument");
                }
            }
            i += 1;
        }

        if bake_world {
            let code = match world::baker::bake_all_world_scenes() {
                Ok(()) => 0,
                Err(err) => {
                    godot_error!("WORLD BAKE FAILED: {err}");
                    1
                }
            };
            self.base().get_tree().quit_ex().exit_code(code).done();
            return;
        }

        godot_print!("Frizzy Foe boot: ready start");
        let map = Arc::new(IslandMap::new());
        let mats = match MaterialPalette::load_from_assets() {
            Ok(m) => Box::new(m),
            Err(err) => {
                godot_error!("Frizzy Foe failed to load baked materials: {err}");
                return;
            }
        };
        godot_print!("Frizzy Foe boot: materials loaded");
        let mesh_cache = Box::new(MeshCache::new());
        let shader_globals = ShaderGlobalNames::new();
        Self::apply_initial_shader_globals(&shader_globals);

        let mut root_n3d = self.to_gd().upcast::<Node3D>();
        let mut root_node = self.to_gd().upcast::<Node>();

        let (mut settings, settings_warnings) = load_game_settings_from_user_dir();
        for warning in settings_warnings {
            godot_warn!("game_settings.cfg: {warning}");
        }
        if story_cli.skip_cinematics {
            settings.skip_cinematics = true;
        }
        apply_audio_settings_to_server(&settings);

        let mut audio = Box::new(AudioBank::new(&mut root_node));
        let mut music = MusicController::new(&mut root_node);
        let mut pa_system = PaSystem::new(&mut root_node);
        let mut chaos = ChaosManager::new();
        let mut activities = ActivityTracker::new(compute_world_activities(&map));
        let mut streamer = match WorldStreamer::attach(&root_n3d, Arc::clone(&map)) {
            Ok(s) => Box::new(s),
            Err(err) => {
                godot_error!("Frizzy Foe failed to attach baked IslandWorld: {err}");
                pa_system.shutdown();
                music.shutdown();
                audio.shutdown();
                return;
            }
        };
        godot_print!("Frizzy Foe boot: streamer attached");
        let mut elevators = match ElevatorRuntimeController::attach(streamer.building_streamer(), &mats) {
            Ok(e) => e,
            Err(err) => {
                godot_error!("Frizzy Foe failed to initialize elevators: {err}");
                streamer.shutdown();
                pa_system.shutdown();
                music.shutdown();
                audio.shutdown();
                return;
            }
        };
        // Hide any legacy baked IslandWorld/Activities nodes so ActivityWorld is the single canonical 3D owner.
        if let Some(mut baked_activities) = root_n3d
            .get_node_or_null("IslandWorld/Activities")
            .and_then(|n| n.try_cast::<Node3D>().ok())
        {
            baked_activities.set_visible(false);
        }
        let mut activity_world =
            ActivityWorld::new(&mut root_n3d, activities.layout(), &mats, &mesh_cache);
        let mut props = Box::new(PropWorld::new());
        let mut npcs = Box::new(NpcWorld::new(&mut root_n3d, &mats, &mesh_cache));
        npcs.init_world_pedestrians(&map);
        npcs.spawn_showcase_cast(&map);
        let mut stray_dog = StrayDogController::mount(&mut root_n3d, &mats, &mesh_cache);
        let stray_dog_node = root_n3d
            .get_node_or_null("StrayDog")
            .and_then(|n| n.try_cast::<Node3D>().ok());
        let mut cleaning_bots = CleaningBotPool::mount(&mut root_n3d, &mats, &mesh_cache);
        let mut vehicles = Box::new(VehicleWorld::new(&mut root_n3d, &map, &mats, &mesh_cache));

        let automated_run = smoke_mode
            || capture_dir.is_some()
            || capture_vehicles_dir.is_some()
            || capture_people_dir.is_some()
            || capture_people_anim_dir.is_some()
            || capture_ferret_dir.is_some()
            || capture_bmx_dir.is_some()
            || capture_wardrobe_dir.is_some()
            || capture_pack4_dir.is_some()
            || bench_dir.is_some();
        // Start right at the joyful Apple Orchard & Farm Market (Concept Art #4!),
        // except non-automated `--story-stage ep1|ep2|ep3|ep4|preclimax|climax1..8|postgame` runs.
        let stage_lower = story_cli
            .stage
            .as_deref()
            .map(|s| s.trim().to_ascii_lowercase());
        let stage_ref = stage_lower.as_deref();
        let is_preclimax_spawn = !automated_run && stage_ref == Some("preclimax");
        let is_climax1_spawn = !automated_run && stage_ref == Some("climax1");
        let is_climax_gallery_spawn = !automated_run
            && matches!(
                stage_ref,
                Some(
                    "climax2"
                        | "climax3"
                        | "climax4"
                        | "climax5"
                        | "climax6"
                        | "climax7"
                        | "climax8"
                        | "postgame"
                )
            );
        let start_lm = if !automated_run {
            match stage_ref {
                Some("ep1") => LandmarkId::FireLookout,
                Some("ep2") => LandmarkId::CulDeSacsPools,
                Some("ep3") => LandmarkId::CityArtMuseum,
                Some("ep4") => LandmarkId::MetroSkybridgePlaza,
                Some("preclimax") => LandmarkId::FireLookout,
                Some(
                    "climax1"
                    | "climax2"
                    | "climax3"
                    | "climax4"
                    | "climax5"
                    | "climax6"
                    | "climax7"
                    | "climax8"
                    | "postgame",
                ) => LandmarkId::ObservationDome,
                _ => LandmarkId::AppleOrchardMarket,
            }
        } else {
            LandmarkId::AppleOrchardMarket
        };
        let start_spec = start_lm.spec();
        let (start_origin, start_lm_yaw) = streamer.landmark_world_pose(start_lm);
        let (start_pos, start_yaw) = if is_preclimax_spawn {
            let sx = MAIN_HOARD_DEN_XZ_M[0] + PRECLIMAX_SPAWN_OFFSET_M[0];
            let sz = MAIN_HOARD_DEN_XZ_M[1] + PRECLIMAX_SPAWN_OFFSET_M[2];
            let pos = Vector3::new(sx, map.height(sx, sz) + PRECLIMAX_SPAWN_OFFSET_M[1], sz);
            let dome_spec = LandmarkId::ObservationDome.spec();
            let yaw = (dome_spec.x - sx).atan2(dome_spec.z - sz);
            (pos, yaw)
        } else if is_climax1_spawn {
            let intake_world = local_to_world(
                start_origin,
                start_lm_yaw,
                Vector3::new(
                    DOME_INTAKE_VENT_LOCAL_M[0],
                    DOME_INTAKE_VENT_LOCAL_M[1],
                    DOME_INTAKE_VENT_LOCAL_M[2],
                ),
            );
            let spawn_world = local_to_world(
                start_origin,
                start_lm_yaw,
                Vector3::new(
                    DOME_INTAKE_VENT_LOCAL_M[0] + CLIMAX_INTAKE_SPAWN_OFFSET_M[0],
                    0.0,
                    DOME_INTAKE_VENT_LOCAL_M[2] + CLIMAX_INTAKE_SPAWN_OFFSET_M[2],
                ),
            );
            let pos = Vector3::new(
                spawn_world.x,
                map.height(spawn_world.x, spawn_world.z) + CLIMAX_INTAKE_SPAWN_OFFSET_M[1],
                spawn_world.z,
            );
            let yaw = (intake_world.x - pos.x).atan2(intake_world.z - pos.z);
            (pos, yaw)
        } else if is_climax_gallery_spawn {
            let gallery_pos = local_to_world(
                start_origin,
                start_lm_yaw,
                Vector3::new(
                    DOME_RING_ENTRY_LOCAL_M[0],
                    DOME_RING_ENTRY_LOCAL_M[1] + 0.85,
                    DOME_RING_ENTRY_LOCAL_M[2],
                ),
            );
            let yaw = (start_origin.x - gallery_pos.x).atan2(start_origin.z - gallery_pos.z);
            (gallery_pos, yaw)
        } else {
            (
                Vector3::new(
                    start_origin.x + start_spec.spawn_offset[0],
                    start_origin.y + 0.85,
                    start_origin.z + start_spec.spawn_offset[2],
                ),
                start_lm_yaw,
            )
        };

        let mut grass_field = GrassField::mount(&mut root_n3d, &mats);
        grass_field.update(
            start_pos
                + Vector3::new(
                    PREWARM_CAM_OFFSET[0],
                    PREWARM_CAM_OFFSET[1],
                    PREWARM_CAM_OFFSET[2],
                ),
            start_pos,
        );
        let mut ferret = FerretAgent::new_boxed(
            &mut root_n3d,
            start_pos,
            start_yaw + std::f32::consts::PI,
            &mats,
            &mesh_cache,
        );
        let mut camera = OrbitCamera::new(&mut root_n3d, start_pos, start_yaw + 0.35);
        let host_root = root_n3d.clone();
        let mut underwater =
            UnderwaterController::new(&mut root_n3d, &host_root, &mesh_cache, &mats);
        let vfx_shaders = VfxShaderPalette::new();
        let mut hud = match HudController::new(&mut root_node, &vfx_shaders) {
            Ok(h) => Box::new(h),
            Err(err) => {
                godot_error!("Frizzy Foe failed to initialize HUD: {err}");
                underwater.shutdown();
                if camera.camera.is_instance_valid() {
                    camera.camera.queue_free();
                }
                if ferret.body.is_instance_valid() {
                    ferret.body.queue_free();
                }
                if let Some(mut particles) = root_n3d.get_node_or_null("FerretParticles")
                    && particles.is_instance_valid()
                {
                    particles.queue_free();
                }
                grass_field.shutdown();
                pa_system.shutdown();
                music.shutdown();
                audio.shutdown();
                activity_world.shutdown();
                elevators.shutdown();
                streamer.shutdown();
                stray_dog.shutdown();
                cleaning_bots.shutdown();
                npcs.shutdown();
                vehicles.shutdown();
                return;
            }
        };
        let activity_journal = Box::new(ActivityJournal::new(&mut hud.layer, activities.layout()));
        let wardrobe = WardrobeOverlay::new_boxed(
            &mut hud.layer,
            &ferret.shared_assets,
            &mats,
            &mesh_cache,
            &vfx_shaders,
        );
        let controls_menu = Box::new(ControlsMenu::new(&mut hud.layer));
        let mut menus = Box::new(GameMenuController::new(&mut root_node));
        let save_summaries = list_save_slot_summaries();
        let has_mp_cli = cli_host_port.is_some() || cli_join_target.is_some();
        let start_on_main = should_start_on_main_menu(
            is_script_run,
            automated_run,
            story_cli.stage.is_some(),
            cli_force_main_menu,
            cli_skip_main_menu || has_mp_cli,
        );
        let mut mp_prefs = MultiplayerPrefs::load_from_user_dir();
        if let Some(name_override) = cli_player_name {
            mp_prefs.player_name = sanitize_player_name(&name_override);
        }
        menus.set_multiplayer_profile(&mp_prefs.player_name, mp_prefs.color_idx);
        let remote_ferrets = Box::new(RemoteFerretManager::new(
            &mut root_n3d,
            ferret.shared_assets.clone(),
            (*mats).clone(),
            (*mesh_cache).clone(),
        ));
        let multiplayer = Box::new(MultiplayerSession::new());
        let last_synced_gear_mask = ferret.gear.equipped_mask().words();
        let elevator_picker = ElevatorFloorPicker::new(&mut root_node);
        let mut touch_controls = Box::new(TouchControlsOverlay::new(&mut root_node));
        let mut input = Box::new(InputManager::new_loading_config());
        let _lifecycle_listener = mount_mobile_lifecycle_listener(&mut root_node);
        let initial_quality_tier = settings
            .graphics_quality
            .resolve(input.platform_caps().is_mobile_os);
        let initial_quality_profile = GraphicsQualityProfile::for_tier(initial_quality_tier);
        apply_graphics_quality_profile(
            &root_n3d,
            &mut grass_field,
            &mut streamer,
            &mut camera,
            initial_quality_profile,
            true,
        );
        apply_ui_scale_to_window(&root_node, settings.ui_scale);
        ferret
            .rig
            .set_fur_shell_count(initial_quality_profile.fur_shell_count);
        let ability_vfx = Box::new(AbilityWorldVfx::new(&mut root_n3d, &mats, &mesh_cache, &vfx_shaders));
        let debug_overlay = DebugOverlay::new(&mut root_node);
        let perf_collector = PerfCollector::new();
        let perf_budgets = PerfBudgets::default();
        let perf_history = Box::new(PerfHistory::new());
        let bench_runner = bench_dir.map(|dir| PerfBenchRunner::new(dir, perf_budgets));

        // Activate nearby static landmarks' scene-owned props, NPCs, gags, hoard dens, spinners, and interior lighting.
        let mut active_cave_gags: HashMap<SecretSiteId, Vec<CaveGagSpec>> = HashMap::new();
        let ev = streamer.update(start_pos, false);
        elevators.sync_runtime_lifecycle(streamer.building_streamer_mut());
        let mut initial_activated_ids = Vec::with_capacity(ev.activated.len());
        for act in ev.activated {
            let (lm_origin, lm_yaw) = streamer.landmark_world_pose(act.id);
            props.attach_scene_batch(
                act.scene_props,
                act.spawns.gags,
                act.hoard_den,
                act.resolved_spinners,
                act.id,
            );
            npcs.spawn_landmark_batch(act.id, lm_origin, lm_yaw, &act.spawns.npcs);
            initial_activated_ids.push(act.id);
        }
        for dead_cave in ev.caves.deactivated {
            active_cave_gags.remove(&dead_cave);
        }
        for cave_act in ev.caves.activated {
            active_cave_gags.insert(cave_act.id, cave_act.gags);
        }
        npcs.update_ambient_streaming(start_pos);
        if chaos.visit_landmark(start_lm) {
            activities.on_landmark_discovered();
        }
        let prev_chaos_score = chaos.total_score;
        let mut story = StoryRuntime::new(story_cli, automated_run);
        story.set_script_run(is_script_run);
        story.set_skip_cinematics(settings.skip_cinematics);
        if !is_script_run && !automated_run {
            apply_display_settings_to_server(&settings);
        }
        camera.set_base_fov_deg(settings.base_fov_deg);
        camera.set_shake_enabled(settings.screen_shake_enabled);
        camera.set_automated_run(automated_run);
        camera.set_skip_cinematics(story.state().skip_cinematics);
        let mut story_overlay = Box::new(StoryWorldOverlay::mount(&mut root_n3d, story.biome_moods()));
        let ep1_lookout_points = story_overlay.ep1_lookout_points(&map);
        let ep2_perfection_points = story_overlay.ep2_perfection_points(&map);
        let ep3_museum_points = story_overlay.ep3_museum_points(&map);
        let ep4_mega_points = story_overlay.ep4_megalopolis_points(&map);
        story_overlay.populate_ep1_overlays(&map, &mats, &mesh_cache, story.config().clue_mark);
        story_overlay.populate_ep2_overlays(&map, &mats, &mesh_cache, story.config().clue_mark);
        story_overlay.populate_ep3_overlays(&map, &mats, &mesh_cache, story.config().clue_mark);
        story_overlay.populate_ep4_overlays(&map, &mats, &mesh_cache, story.config().clue_mark);
        story_overlay.populate_pa_loudspeakers(&map, &mats, &mesh_cache);
        let last_ep1_dog_gate_open = story.is_ep1_dog_gate_open();
        story_overlay.set_ep1_dog_gate_open(last_ep1_dog_gate_open);
        story_overlay.set_ep2_skate_barricade_open(story.is_ep2_skate_barricade_open());
        story_overlay.set_ep2_cloche_popped(story.is_ep2_cloche_popped());
        story_overlay.set_ep3_vault_open(story.is_ep3_vault_open());
        story_overlay.set_ep3_photo_taken(story.is_ep3_photo_taken());
        let ep4_turnstile_jammed = story.is_ep4_turnstile_jammed();
        let ep4_rail_derailed = story.is_ep4_rail_derailed();
        let ep4_trophy_taken = story.is_ep4_trophy_taken();
        let preclimax_dome_locked = story.is_preclimax_dome_locked();
        story_overlay.set_ep4_turnstile_jammed(ep4_turnstile_jammed);
        story_overlay.set_ep4_atrium_unlocked(ep4_rail_derailed || ep4_trophy_taken);
        story_overlay.set_ep4_trophy_taken(ep4_trophy_taken);
        story_overlay.set_dome_frosted_shutters_raised(preclimax_dome_locked);
        vehicles.set_rail_schedule_state(
            RailLoopId::MegalopolisLoop,
            if ep4_rail_derailed {
                RailScheduleState::DerailedFestive
            } else {
                RailScheduleState::OnTime
            },
        );
        let ep1_completed = story.state().episodes_completed[EpisodeId::Ep1.index()];
        let ep2_completed = story.state().episodes_completed[EpisodeId::Ep2.index()];
        let ep3_completed = story.state().episodes_completed[EpisodeId::Ep3.index()];
        let initial_dog_pos = if ep1_completed {
            ep1_lookout_points.ranger_pos
        } else {
            ep1_lookout_points.dog_start_pos
        };
        let to_ranger = ep1_lookout_points.ranger_pos - initial_dog_pos;
        let initial_dog_yaw = if to_ranger.length_squared() > 1e-4 {
            to_ranger.x.atan2(to_ranger.z)
        } else {
            0.0
        };
        stray_dog.set_active(true, initial_dog_pos, initial_dog_yaw);
        stray_dog.set_clip(if ep1_completed {
            DogAnimClip::HappyTailWag
        } else if last_ep1_dog_gate_open {
            DogAnimClip::EchoChase
        } else {
            DogAnimClip::TreelineLurk
        });
        let main_hoard_den = match MainHoardDenController::mount(
            &mut root_n3d,
            &map,
            &mats,
            &mesh_cache,
            story.config().clue_mark,
            story.state().hoard_den_stage,
        ) {
            Ok(den) => {
                props.hoard_dens.push(den.hoard_den_info());
                den
            }
            Err(err) => {
                godot_error!("Frizzy Foe failed to mount MainHoardDen: {err}");
                MainHoardDenController::new()
            }
        };
        let mut climax_dome = match ClimaxDomeController::mount(
            &mut root_n3d,
            &map,
            &mats,
            &mesh_cache,
            story.config().clue_mark,
        ) {
            Ok(dome) => dome,
            Err(err) => {
                godot_error!("Frizzy Foe failed to mount ClimaxDomeSetPieces: {err}");
                ClimaxDomeController::new()
            }
        };
        let initial_postgame = story.is_postgame_sandbox();
        climax_dome.sync_from_story(
            story.is_climax_vent_dumped(),
            story.is_climax_drawer_open(),
            story.is_climax_console_shattered(),
            initial_postgame,
        );
        if initial_postgame {
            story_overlay.apply_postgame_celebration_unlock();
            cleaning_bots.set_postgame_party(true);
        }
        let initial_beat6 = matches!(story.state().phase, StoryPhase::Climax(ClimaxBeat::Beat6));
        let initial_moods = story.biome_moods();
        npcs.set_biome_moods(&initial_moods);
        npcs.set_story_local_act(
            StoryLocalId::Founder,
            founder_act_for_phase(story.state().phase),
        );
        npcs.set_story_local_act(
            StoryLocalId::LookoutRanger,
            Some(lookout_ranger_act(
                ep1_completed,
                story.was_trigger_fired("T_EP1_CLIPBOARD"),
            )),
        );
        npcs.set_story_local_act(
            StoryLocalId::HoaPresident,
            Some(hoa_president_act(ep2_completed)),
        );
        if ep2_completed {
            npcs.set_story_local_act(
                StoryLocalId::SkateParkKid,
                Some(StoryActKind::SkateOllieWhoop),
            );
        }
        npcs.set_story_local_act(
            StoryLocalId::MuseumCurator,
            Some(if ep3_completed {
                StoryActKind::CrayonSlipAndLaugh
            } else {
                StoryActKind::WhiteGlovePose
            }),
        );
        for lm_id in initial_activated_ids {
            let mood = initial_moods[episode_for_landmark(lm_id).index()];
            story_overlay.on_landmark_activated(lm_id, mood);
        }
        let (last_biome_madness, last_dome_frost, last_story_celebration) =
            story.shader_global_targets();
        Self::push_story_shader_globals(
            &shader_globals,
            last_biome_madness,
            last_dome_frost,
            last_story_celebration,
        );
        if !automated_run && !start_on_main {
            audio.play(SfxKind::LandmarkFanfare, 0.0, -6.0);
        }
        if start_on_main {
            menus.open_main_menu();
            hud.set_gameplay_hud_visible(false);
            music.set_menu_ducked(true);
            PhysicsServer3D::singleton().set_active(false);
            Input::singleton().set_mouse_mode(MouseMode::VISIBLE);
        }
        let touch_modal_blocked = start_on_main || automated_run;
        touch_controls.sync_visibility(
            input.should_show_touch_controls(),
            touch_modal_blocked,
            &mut input,
        );
        hud.set_touch_controls_visible(touch_controls.is_visible());
        if input.should_show_touch_controls() || input.platform_caps().is_mobile_os {
            Input::singleton().set_mouse_mode(MouseMode::VISIBLE);
        }
        let joy_cb = self.base().callable("_on_joy_connection_changed");
        let mut input_srv = Input::singleton();
        if !input_srv.is_connected("joy_connection_changed", &joy_cb) {
            input_srv.connect("joy_connection_changed", &joy_cb);
        }

        // Guard startup shader pre-warmer behind live desktop RenderingDevice so --headless and
        // mobile GPUs (Android/iOS) avoid 381 synchronous boot shader compiles and driver RSS spikes.
        let (prewarm_rig, prewarm_done) =
            if perf_collector.has_rendering_device() && !input.platform_caps().is_mobile_os {
            hud.set_prewarm_active(true);
            underwater.set_prewarm_active(true);
            // Aim camera at the landing orchard right away so real terrain/shadow passes warm during prewarm.
            camera.camera.set_global_position(
                start_pos
                    + Vector3::new(
                        PREWARM_CAM_OFFSET[0],
                        PREWARM_CAM_OFFSET[1],
                        PREWARM_CAM_OFFSET[2],
                    ),
            );
            camera
                .camera
                .look_at(start_pos + Vector3::new(0.0, 1.5, 0.0));
            let activity_prewarm = activity_world.materials_for_prewarm();
            let (grass_prewarm_mesh, grass_prewarm_mats) = grass_field.prewarm_handles();
            let sample_skinned_person = npcs.skinned_person(PersonKind::OrchardFarmer);
            let world_mm_prewarm = streamer.multimesh_prewarm_entries();
            let mut rig = ShaderPrewarmRig::spawn(
                &mut root_n3d,
                &mats,
                vehicles.material_set(),
                npcs.person_material_set(),
                &ferret.shared_assets,
                &activity_prewarm,
                grass_prewarm_mesh,
                &grass_prewarm_mats,
                world_mm_prewarm,
                sample_skinned_person,
                &mesh_cache,
                &vfx_shaders,
            );
            rig.align_to_camera(&camera.camera);
            (Some(rig), false)
        } else {
            (None, true)
        };

        let bstats = streamer.building_stream_stats();
        let renderer_name = RenderingServer::singleton().get_current_rendering_method();
        godot_print!(
            "Frizzy Foe ready! Chunks={} Landmarks={} Bldgs={}/{} Floors={}/{} Cache={} Lights={} Props={} Npcs={} Traffic={} WorldPeds={} GpuTelemetry={} PrewarmActive={} MobileOs={} Quality={:?} Renderer={}",
            streamer.loaded_chunk_count(),
            streamer.loaded_landmark_count(),
            bstats.loaded_buildings,
            bstats.registered_buildings,
            bstats.loaded_floors,
            bstats.total_realized_floors,
            bstats.cached_floor_scenes,
            bstats.active_interior_lights,
            props.props.len(),
            npcs.npcs.len(),
            vehicles.traffic_vehicle_count(),
            npcs.pedestrian_sim_count(),
            perf_collector.has_rendering_device(),
            !prewarm_done,
            input.platform_caps().is_mobile_os,
            initial_quality_tier,
            renderer_name
        );

        self.state = Some(Box::new(GameState {
            map,
            shader_globals,
            audio,
            chaos,
            activities,
            activity_world,
            streamer,
            elevators,
            grass_field,
            underwater,
            ferret,
            camera,
            props,
            npcs,
            stray_dog,
            stray_dog_node,
            cleaning_bots,
            vehicles,
            hud,
            activity_journal,
            wardrobe,
            controls_menu,
            menus,
            settings,
            save_summaries,
            controls_return_target: None,
            physics_paused: start_on_main,
            title_orbit_angle_rad: start_yaw + 0.35,
            title_orbit_anchor: start_pos,
            play_time_secs: 0.0,
            is_script_run,
            is_headless_display: DisplayServer::singleton().get_name() == GString::from("headless"),
            was_window_focused: true,
            debug_intercept_quit: false,
            debug_quit_requested: false,
            elevator_picker,
            active_elevator_picker_idx: None,
            touch_controls,
            input,
            story,
            story_overlay,
            main_hoard_den,
            climax_dome,
            ep1_lookout_points,
            ep2_perfection_points,
            ep3_museum_points,
            ep4_mega_points,
            was_in_museum_vent: false,
            was_in_lighthouse_vent: false,
            was_in_dome_vent: false,
            ep3_lobby_bots_active: false,
            dome_bots_active: false,
            beat6_active: initial_beat6,
            beat6_orbit_entered: false,
            soft_look_cooldown_secs: 0.0,
            last_ep1_dog_gate_open,
            music,
            pa_system,
            last_biome_madness,
            last_dome_frost,
            last_story_celebration,
            ability_vfx,
            time_stop_queue: DeferredTimeStopQueue::new(),
            v_hold_secs: 0.0,
            v_hold_detonated: false,
            ambient_stream_accum_secs: 0.0,
            vehicle_ram_cooldown_secs: 0.0,
            ferret_gag_cooldown_secs: 0.0,
            tackle_cooldown_secs: 0.0,
            prev_chaos_score,
            prev_vehicle_pos: None,
            last_rider_vel: Vector3::ZERO,
            last_mounted_is_trick_ride: false,
            last_trick_in_air: false,
            last_trick_combo_count: 0,
            last_trick_hint: None,
            queued_tailwhip: false,
            debug_input: None,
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
            nearest_landmark: start_lm,
            active_landmark: Some(start_lm),
            nearest_dist_m: start_spec.spawn_offset[0].hypot(start_spec.spawn_offset[2]),
            prompt_buf: String::with_capacity(96),
            has_prompt: false,
            prompt_scan_accum_secs: PROMPT_SCAN_INTERVAL_SECS,
            last_prompt_input_rev: u64::MAX,
            last_shader_ferret_pos: None,
            prewarm_stats: prewarm_rig.as_ref().map(|r| r.stats),
            prewarm_rig,
            prewarm_last_compiles: 0,
            prewarm_frames: 0,
            prewarm_done,
            smoke_mode,
            smoke_frame: 0,
            smoke_physics_history: RingHistory::new(),
            smoke_worst_stream_ms: 0.0,
            bench_runner,
            bench_finished: false,
            capture_dir,
            capture_vehicles_dir,
            vehicle_studio: None,
            capture_people_dir,
            capture_people_anim_dir,
            people_studio: None,
            capture_ferret_dir,
            ferret_studio: None,
            capture_bmx_dir,
            capture_wardrobe_dir,
            capture_pack4_dir,
            capture_frame: 0,
            capture_render_frames: 0,
            capture_start_frames_drawn: 0,
            capture_shot: 0,
            pending_teleport: None,
            pending_teleport_pos: None,
            active_cave_gags,
            mats,
            mesh_cache,
            multiplayer,
            remote_ferrets,
            mp_prefs,
            mp_events_scratch: Vec::with_capacity(16),
            mp_samples_scratch: Vec::with_capacity(MAX_PLAYERS),
            mp_hud_friends_scratch: Vec::with_capacity(HUD_MAX_REMOTE_FRIENDS),
            mp_peer_ids_scratch: Vec::with_capacity(MAX_PLAYERS),
            mp_ability_events_scratch: Vec::with_capacity(8),
            mp_elev_samples_scratch: Vec::with_capacity(16),
            mp_elev_net_scratch: Vec::with_capacity(16),
            mp_elev_last_sent: Vec::with_capacity(16),
            cam_exclude_rids_scratch: Vec::with_capacity(8),
            last_synced_gear_mask,
            mp_last_world_state_sent: None,
            mp_world_state_accum_secs: MP_WORLD_STATE_SYNC_INTERVAL_SECS,
            mp_elev_sync_accum_secs: MP_ELEVATOR_SYNC_INTERVAL_SECS,
            mp_elev_heartbeat_secs: 0.0,
            mp_was_modal_open: false,
            mp_dook_broadcast_timer: 0.0,
            mp_hud_dirty_accum_secs: MP_HUD_SYNC_INTERVAL_SECS,
            mp_last_menu_sync_secs: -1.0,
            mp_cached_max_players: MAX_PLAYERS as u8,
            mp_cached_ping_ms: 0,
            mp_last_sprint: false,
            mp_last_jump_held: false,
            mp_clock_secs: 0.0,
            mp_world_clock_secs: 0.0,
            mp_world_clock_snap_pending: false,
            mp_clock_drift_secs: 0.0,
        }));
        if let Some(st) = &mut self.state {
            Self::sync_story_bots(st, start_pos);
            if let Some(port) = cli_host_port {
                let name = st.mp_prefs.player_name.clone();
                let color = st.mp_prefs.color_idx;
                match Self::mp_start_host(st, port, MAX_PLAYERS as u8, &name, color) {
                    Ok(bound_port) => {
                        godot_print!(
                            "Multiplayer host started on UDP port {bound_port} (code: {})",
                            st.multiplayer.join_code()
                        );
                    }
                    Err(err) => {
                        godot_error!("CLI --host failed: {err}");
                    }
                }
            } else if let Some(target) = cli_join_target {
                let name = st.mp_prefs.player_name.clone();
                let color = st.mp_prefs.color_idx;
                match Self::mp_start_join(st, &target, &name, color) {
                    Ok(()) => {
                        godot_print!("Multiplayer joining '{target}' as '{name}'...");
                    }
                    Err(err) => {
                        godot_error!("CLI --join failed: {err}");
                    }
                }
            }
            Self::mp_sync_menu_snapshot(st, true);
        }
    }

    fn exit_tree(&mut self) {
        let joy_cb = self.base().callable("_on_joy_connection_changed");
        let mut input_srv = Input::singleton();
        if input_srv.is_connected("joy_connection_changed", &joy_cb) {
            input_srv.disconnect("joy_connection_changed", &joy_cb);
        }
        PhysicsServer3D::singleton().set_active(true);
        if let Some(st) = &mut self.state {
            st.perf_collector.set_measure_render_time(None, false);
            if let Some(rig) = st.prewarm_rig.take() {
                rig.shutdown();
            }
            if let Some(rig) = st.vehicle_studio.take() {
                rig.shutdown();
            }
            if let Some(rig) = st.people_studio.take() {
                rig.shutdown();
            }
            if let Some(rig) = st.ferret_studio.take() {
                rig.shutdown();
            }
            st.touch_controls.shutdown();
            st.elevator_picker.shutdown();
            st.active_elevator_picker_idx = None;
            st.multiplayer.disconnect();
            st.remote_ferrets.shutdown();
            st.menus.shutdown();
            st.wardrobe.shutdown();
            st.hud.shutdown();
            st.debug_overlay.shutdown();
            st.story.shutdown();
            st.climax_dome.shutdown();
            st.main_hoard_den.shutdown();
            st.story_overlay.shutdown();
            st.pa_system.shutdown();
            st.music.shutdown();
            st.audio.shutdown();
            st.ability_vfx.shutdown();
            st.activity_world.shutdown();
            st.underwater.shutdown();
            st.grass_field.shutdown();
            st.elevators.shutdown();
            st.streamer.shutdown();
            st.stray_dog_node = None;
            st.stray_dog.shutdown();
            st.cleaning_bots.shutdown();
            st.npcs.shutdown();
            st.vehicles.shutdown();
        }
        self.state = None;
    }

    fn input(&mut self, event: Gd<InputEvent>) {
        let host = self.to_gd().upcast::<Node3D>();
        let mut viewport = host.get_viewport();
        let Some(st) = &mut self.state else { return };
        if Self::is_automated_run(st) {
            return;
        }
        if st.menus.is_text_input_focused() {
            return;
        }

        if let Some(outcome) = st.input.handle_event(&event) {
            match outcome {
                CaptureOutcome::Captured(res) => {
                    let msg = if let Some(other) = res.swapped_with {
                        format!(
                            "Swapped {} ↔ {} • Saved!",
                            res.action.display_name(),
                            other.display_name()
                        )
                    } else {
                        format!("Bound {} • Saved!", res.action.display_name())
                    };
                    if let Err(err) = st.input.save_config() {
                        godot_error!("controls_config save failed: {err}");
                        st.controls_menu.set_status_message("Save failed (see log)");
                    } else {
                        st.controls_menu.set_status_message(&msg);
                    }
                    st.hud.mark_dirty();
                }
                CaptureOutcome::Cancelled => {
                    st.controls_menu.set_status_message("Rebind cancelled.");
                }
                CaptureOutcome::ConsumedWhileCapturing => {}
            }
            return;
        }

        let modal_open = Self::is_modal_open(st);
        let vp_size = viewport
            .as_ref()
            .map(|vp| vp.get_visible_rect().size)
            .filter(|sz| sz.x > 1.0 && sz.y > 1.0)
            .unwrap_or(Vector2::new(1280.0, 720.0));
        if !modal_open
            && st.touch_controls.is_visible()
            && st.touch_controls.handle_input_event(&event, vp_size)
        {
            return;
        }
        if let Ok(mm) = event.clone().try_cast::<InputEventMouseMotion>() {
            if mm.get_device() != -1
                && !modal_open
                && Input::singleton().get_mouse_mode() == MouseMode::CAPTURED
            {
                let s = st.input.profile.settings;
                let mut rel = mm.get_relative() * s.look_sensitivity;
                if s.invert_look_x {
                    rel.x = -rel.x;
                }
                if s.invert_look_y {
                    rel.y = -rel.y;
                }
                st.camera.add_mouse_look(rel);
                st.camera.notify_look_input((rel.length() / 40.0).clamp(0.0, 1.0));
            }
        } else if let Ok(mb) = event.clone().try_cast::<InputEventMouseButton>() {
            if mb.get_device() != -1
                && mb.is_pressed()
                && mb.get_button_index() == MouseButton::LEFT
                && !modal_open
                && !st.input.should_show_touch_controls()
                && !st.input.platform_caps().is_mobile_os
            {
                Input::singleton().set_mouse_mode(MouseMode::CAPTURED);
            }
        } else if let Ok(ke) = event.try_cast::<InputEventKey>() {
            if ke.is_pressed() && !ke.is_echo() {
                match ke.get_keycode() {
                    Key::F3 => {
                        let mode = st.debug_overlay.cycle_mode();
                        let vp_rid = viewport.as_ref().map(|vp| vp.get_viewport_rid());
                        if mode == DebugOverlayMode::Off {
                            st.perf_collector.set_measure_render_time(vp_rid, false);
                            st.perf_collector.reset_deltas();
                            st.last_sample = None;
                        } else {
                            st.perf_collector.set_measure_render_time(vp_rid, true);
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
                    _ => {}
                }
            }
        }
    }

    fn process(&mut self, delta: f64) {
        let proc_start = Instant::now();
        let host = self.to_gd().upcast::<Node3D>();
        let viewport = host.get_viewport();
        let viewport_rid = viewport.as_ref().map(|vp| vp.get_viewport_rid());
        let active_cam_opt = viewport.and_then(|vp| vp.get_camera_3d());
        let Some(st) = &mut self.state else { return };
        let dt_secs = delta.clamp(0.0001, 0.25);
        st.last_render_delta_secs = dt_secs as f32;
        st.mp_clock_secs += dt_secs;
        let mp_is_client = st.multiplayer.role() == SessionRole::Client;
        if mp_is_client && st.mp_clock_drift_secs.abs() > MP_CLOCK_SYNC_DRIFT_SECS {
            let rate_adj = (st.mp_clock_drift_secs * MP_CLOCK_RATE_NUDGE_GAIN)
                .clamp(-MP_CLOCK_MAX_RATE_NUDGE, MP_CLOCK_MAX_RATE_NUDGE);
            let step = dt_secs * (1.0 + rate_adj);
            let consume = (step - dt_secs).clamp(
                -st.mp_clock_drift_secs.abs(),
                st.mp_clock_drift_secs.abs(),
            );
            st.mp_world_clock_secs += step;
            st.mp_clock_drift_secs -= consume;
        } else {
            st.mp_world_clock_secs += dt_secs;
        }
        Self::mp_poll_and_dispatch(st, dt_secs as f32, &host);

        let paused = Self::is_gameplay_paused(st);
        Self::set_physics_paused(st, paused);
        let in_main_flow = st.menus.is_main_menu_flow()
            || matches!(st.controls_return_target, Some(MenuReturnTarget::MainMenu));

        if !st.prewarm_done {
            Self::update_dynamic_shader_globals(&st.shader_globals, st.world_secs);
            Self::step_shader_prewarm(st, viewport_rid);
            st.last_timings.process_ms = proc_start.elapsed().as_secs_f32() * MS_PER_SEC_F32;
            return;
        }

        if in_main_flow {
            st.world_secs += dt_secs;
            Self::update_dynamic_shader_globals(&st.shader_globals, st.world_secs);
            st.title_orbit_angle_rad = (st.title_orbit_angle_rad
                + dt_secs as f32 * TITLE_ORBIT_SPEED_RAD_S)
                .rem_euclid(std::f32::consts::TAU);
            let (sa, ca) = st.title_orbit_angle_rad.sin_cos();
            let anchor = st.title_orbit_anchor;
            let cam_pos = Vector3::new(
                anchor.x + sa * TITLE_ORBIT_RADIUS_M,
                anchor.y + TITLE_ORBIT_HEIGHT_M,
                anchor.z + ca * TITLE_ORBIT_RADIUS_M,
            );
            let look_at = anchor + Vector3::new(0.0, TITLE_ORBIT_LOOK_UP_M, 0.0);
            st.camera.override_pose = Some((cam_pos, look_at));
            st.camera.step_visual_pose(dt_secs as f32, anchor, 0.0);
            st.grass_field.update(cam_pos, anchor);
            let cam_water = st.map.water_surface_at(cam_pos.x, cam_pos.z);
            st.underwater.update(
                dt_secs as f32,
                cam_pos,
                0.0,
                st.settings.base_fov_deg,
                cam_water.surface_y_m,
                cam_water.body_kind != WaterBodyKind::None,
            );
        }

        if paused {
            st.hud.set_gameplay_hud_visible(false);
            st.touch_controls
                .sync_visibility(st.input.should_show_touch_controls(), true, &mut st.input);
            st.hud.set_touch_controls_visible(false);
            st.hud.set_multiplayer_status(false, false, 0, 0, 0, &[]);
            Self::mp_sync_menu_snapshot(st, false);
            st.music.update(
                dt_secs as f32,
                st.story.biome_moods(),
                st.story.is_postgame_sandbox(),
                false,
            );
            if let Some(action) = st.controls_menu.poll_and_refresh(&mut st.input) {
                Self::apply_controls_menu_action(st, action);
            }
            let pause_info = Self::build_pause_status_info(st);
            if let Some(cmd) = st.menus.poll_and_refresh(
                &mut st.input,
                &mut st.settings,
                &st.save_summaries,
                &pause_info,
            ) {
                Self::apply_menu_command(st, cmd, &host);
            }
            st.last_timings.process_ms = proc_start.elapsed().as_secs_f32() * MS_PER_SEC_F32;
            return;
        }

        st.play_time_secs += dt_secs;
        let combined_world_scale = combine_world_time_scales(
            st.ferret.ability_state.world_time_scale(),
            st.camera.director_story_time_scale(),
        );
        st.world_secs += dt_secs * f64::from(combined_world_scale);

        Self::update_dynamic_shader_globals(&st.shader_globals, st.world_secs);
        if st.capture_dir.is_some()
            || st.capture_wardrobe_dir.is_some()
            || st.capture_pack4_dir.is_some()
        {
            st.capture_render_frames = st.capture_render_frames.saturating_add(1);
        }

        // Distance-culled 3D activity markers, checkpoint gates & floating race arrow.
        let hud_t0 = Instant::now();
        let interp_frac =
            godot::classes::Engine::singleton().get_physics_interpolation_fraction() as f32;
        st.ferret.update_visual_interpolation(interp_frac);
        let fpos = st.ferret.visual_pos();
        let visual_cam_speed_mps = if st.ferret.mounted_vehicle_idx.is_some() {
            st.last_rider_vel.length()
        } else {
            st.ferret.live_velocity().length()
        };
        if !st.camera.is_underwater && !st.streamer.is_pos_in_cave_or_interior(fpos) {
            let cam_xz = st.camera.camera_pos();
            let sample_xz = if cam_xz.is_finite() { cam_xz } else { fpos };
            st.camera
                .set_dry_terrain_floor_y(Some(st.map.height(sample_xz.x, sample_xz.z)));
        } else {
            st.camera.set_dry_terrain_floor_y(None);
        }
        st.camera
            .step_visual_pose(dt_secs as f32, fpos, visual_cam_speed_mps);
        let active_cam_ref = active_cam_opt
            .as_ref()
            .filter(|cam| cam.is_instance_valid() && cam.is_inside_tree())
            .or_else(|| {
                (st.camera.camera.is_instance_valid() && st.camera.camera.is_inside_tree())
                    .then_some(&st.camera.camera)
            });
        if let Some(cam_ref) = active_cam_ref {
            let cam_pos = cam_ref.get_global_position();
            let cam_pitch = cam_ref
                .get_global_transform()
                .basis
                .col_c()
                .y
                .clamp(-1.0, 1.0)
                .asin();
            let cam_fov = cam_ref.get_fov();
            let cam_water = st.map.water_surface_at(cam_pos.x, cam_pos.z);
            st.underwater.update(
                dt_secs as f32,
                cam_pos,
                cam_pitch,
                cam_fov,
                cam_water.surface_y_m,
                cam_water.body_kind != WaterBodyKind::None,
            );
            st.grass_field.update(cam_pos, fpos);
        }
        let mp_cam_pos = active_cam_ref
            .map(|cam| cam.get_global_position())
            .unwrap_or(fpos);
        Self::mp_sync_visuals_and_hud(st, dt_secs as f32, mp_cam_pos);
        Self::mp_sync_menu_snapshot(st, false);
        st.activity_world
            .update_visuals(&st.activities, fpos, st.world_secs as f32);
        st.streamer.spin_visible_relics(dt_secs as f32);

        // Live Wearables Studio 3D preview stepping & button polling (paused during deterministic capture).
        if st.capture_wardrobe_dir.is_none()
            && st.capture_pack4_dir.is_none()
            && let Some(action) =
                st.wardrobe
                    .step_and_poll(dt_secs as f32, &st.ferret.gear, &st.input)
        {
            Self::apply_wardrobe_action(st, action);
        }
        if let Some(action) = st.controls_menu.poll_and_refresh(&mut st.input) {
            Self::apply_controls_menu_action(st, action);
        }
        if st.menus.is_open() {
            let pause_info = Self::build_pause_status_info(st);
            if let Some(cmd) = st.menus.poll_and_refresh(
                &mut st.input,
                &mut st.settings,
                &st.save_summaries,
                &pause_info,
            ) {
                Self::apply_menu_command(st, cmd, &host);
            }
        }

        // Throttled 12 Hz dirty-checked HUD & dirty-checked Activity Journal refresh decoupled from 60 Hz physics.
        let active_cd_secs = st
            .ferret
            .gear
            .active_ability_gear()
            .map_or(0.0, |k| st.ferret.ability_state.cooldown_remaining(k));
        let hud_time_scale = if st.camera.director_screen_fx_time_mode() != 0
            && !st.ferret.ability_state.is_time_stopped()
        {
            combined_world_scale.min(0.90)
        } else {
            combined_world_scale
        };
        st.hud.set_ability_status(
            active_cd_secs,
            hud_time_scale,
            st.ferret.ability_state.is_time_stopped(),
            st.time_stop_queue.total_hit_count(),
            st.ability_vfx.active_splatien_count(),
        );
        let pack2_hint = if st.ferret.ability_state.psi_crane_secs > 0.0 {
            crate::game::hud::Pack2HudHint::PsiCraneReady
        } else if st.ability_vfx.pack2.mjolnir_out() {
            crate::game::hud::Pack2HudHint::MjolnirPinned
        } else if st.ferret.ability_state.elastic_anchor_secs > 0.0 {
            crate::game::hud::Pack2HudHint::ElasticAnchored
        } else if st.ferret.ability_state.pocket_void_secs > 0.0 {
            crate::game::hud::Pack2HudHint::PocketVoid
        } else if st.ferret.ability_state.ferretzilla_secs > 0.0 {
            let tenths = (st.ferret.ability_state.ferretzilla_scale() * 10.0)
                .round()
                .clamp(10.0, 99.0) as u8;
            crate::game::hud::Pack2HudHint::Ferretzilla {
                scale_tenths: tenths,
            }
        } else if st.ferret.ability_state.nano_noodle_secs > 0.0 {
            let pct = (st.ferret.ability_state.nano_noodle_scale() * 100.0)
                .round()
                .clamp(35.0, 100.0) as u8;
            crate::game::hud::Pack2HudHint::NanoNoodle { scale_pct: pct }
        } else if st.ferret.ability_state.phase_shift_secs > 0.0 {
            crate::game::hud::Pack2HudHint::PhaseShift
        } else if st.ferret.ability_state.espresso_secs > 0.0 {
            crate::game::hud::Pack2HudHint::EspressoHyper
        } else if st.ferret.ability_state.hard_light_secs > 0.0 {
            crate::game::hud::Pack2HudHint::LightCycle
        } else if st.ferret.ability_state.katamari_secs > 0.0 {
            crate::game::hud::Pack2HudHint::KatamariRolling
        } else if st.ability_vfx.pack2.portals_linked() {
            crate::game::hud::Pack2HudHint::PortalsLinked
        } else {
            crate::game::hud::Pack2HudHint::None
        };
        st.hud.set_pack2_gizmo_hint(pack2_hint);
        let pack4_hint = if st.ferret.ability_state.juggler_active_secs > 0.0 {
            crate::game::hud::PACK4_HINT_JUGGLER_SPIKE
        } else if st.ferret.ability_state.zipline_post_a_active {
            crate::game::hud::PACK4_HINT_ZIPLINE_POST_B
        } else if st.ferret.ability_state.velcro_tower_active_secs > 0.0 {
            crate::game::hud::PACK4_HINT_VELCRO_KICK
        } else if st.ferret.ability_state.fishing_hooked
            || st.ferret.ability_state.fishing_reel_secs > 0.0
        {
            crate::game::hud::PACK4_HINT_FISHING_REEL
        } else if st.ferret.ability_state.mole_burrow_secs > 0.0 {
            crate::game::hud::PACK4_HINT_MOLE_BURROW
        } else if st.ferret.ability_state.heli_hover_secs > 0.0 {
            crate::game::hud::PACK4_HINT_CHOPPER_HOVER
        } else if st.ferret.ability_state.stilts_secs > 0.0 {
            crate::game::hud::PACK4_HINT_CIRCUS_STILTS
        } else if st.ferret.ability_state.meteor_hover_secs > 0.0 {
            crate::game::hud::PACK4_HINT_METEOR_HOVER
        } else {
            crate::game::hud::PACK4_HINT_NONE
        };
        st.hud.set_pack4_gizmo_hint(pack4_hint);
        let district = st.map.district_at(fpos.x, fpos.z);
        let prompt = if st.has_prompt {
            Some(st.prompt_buf.as_str())
        } else {
            None
        };
        st.hud
            .set_cinematic_hud_suppressed(st.camera.director_suppress_hud());
        st.hud.set_gameplay_hud_visible(!Self::is_modal_open(st));
        st.hud.update(
            &st.chaos,
            &st.activities,
            &st.ferret.gear,
            district,
            st.active_landmark,
            st.nearest_landmark,
            st.nearest_dist_m,
            fpos,
            prompt,
            &st.input,
            dt_secs as f32,
        );
        let live_vel = if st.ferret.mounted_vehicle_idx.is_some() {
            st.last_rider_vel
        } else {
            st.ferret.live_velocity()
        };
        let horiz_speed_mps = live_vel.x.hypot(live_vel.z);
        let st_ab = &st.ferret.ability_state;
        let boost_ability_active = st_ab.turbo_carve_secs > 0.0
            || st_ab.hydro_dash_secs > 0.0
            || st_ab.mach_blur_secs > 0.0
            || st_ab.espresso_secs > 0.0
            || st_ab.hard_hat_ram_secs > 0.0
            || st_ab.bowling_roll_secs > 0.0
            || st_ab.coaster_loop_secs > 0.0
            || st_ab.octo_chain_secs > 0.0
            || st.ability_vfx.pack4a.zipline_linked()
            || st.ferret.active_ability_speed_mult > 1.35;
        let speed_lines = compute_screen_speed_lines(
            horiz_speed_mps,
            boost_ability_active,
            Self::is_modal_open(st),
        );
        let (flash_strength, flash_color, ripple_progress) =
            st.ability_vfx.juice.screen_fx_snapshot();
        st.hud.set_story_celebration_active(
            st.story.in_celebration() || st.last_story_celebration > 0.001,
        );
        st.hud.set_screen_fx(
            speed_lines,
            flash_strength,
            flash_color,
            ripple_progress,
            st.elapsed_secs as f32,
        );
        st.activity_journal.refresh(&st.activities, &st.input);
        st.last_hud_render_ms = hud_t0.elapsed().as_secs_f32() * MS_PER_SEC_F32;

        if !st.smoke_mode && st.bench_runner.is_none() {
            if st.debug_overlay.mode() != DebugOverlayMode::Off {
                let sample = Self::collect_telemetry(st, viewport_rid, dt_secs as f32, dt_secs);
                let (_, draw_label) = DEBUG_DRAW_CYCLE[st.debug_draw_idx];
                st.debug_overlay.update(
                    &sample,
                    &st.perf_history,
                    &st.last_report,
                    draw_label,
                    dt_secs,
                );
                st.last_sample = Some(sample);
            } else {
                st.elapsed_secs += dt_secs;
                st.perf_collector.set_measure_render_time(viewport_rid, false);
            }
        }

        st.last_timings.process_ms = proc_start.elapsed().as_secs_f32() * MS_PER_SEC_F32;
    }

    fn physics_process(&mut self, delta: f64) {
        let dt = delta.clamp(0.001, 0.05) as f32;
        let host = self.to_gd().upcast::<Node3D>();
        let viewport_rid = host.get_viewport().map(|vp| vp.get_viewport_rid());
        let Some(st) = &mut self.state else { return };
        if !st.prewarm_done {
            return;
        }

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
        if st.capture_vehicles_dir.is_some() {
            Self::step_capture_vehicles(st, dt, &host);
            return;
        }
        if st.capture_people_dir.is_some() {
            Self::step_capture_people(st, dt, &host);
            return;
        }
        if st.capture_people_anim_dir.is_some() {
            Self::step_capture_people_anim(st, dt, &host);
            return;
        }
        if st.capture_ferret_dir.is_some() {
            Self::step_capture_ferret(st, dt, &host);
            return;
        }
        if st.capture_bmx_dir.is_some() {
            Self::step_capture_bmx(st, dt, &host);
            return;
        }
        if st.capture_wardrobe_dir.is_some() {
            Self::step_capture_wardrobe(st, &host);
            return;
        }
        if st.capture_pack4_dir.is_some() {
            Self::step_capture_pack4(st, &host);
            return;
        }

        // Drain mobile OS lifecycle / Android Back flags captured safely by MobileLifecycleListener.
        let lifecycle = take_mobile_lifecycle_events();
        if lifecycle.any() {
            if lifecycle.app_paused || lifecycle.focus_out {
                st.input.clear_transient_inputs();
                st.touch_controls.reset_touches();
                if lifecycle.app_paused
                    && !st.menus.is_open()
                    && !st.multiplayer.is_active()
                    && !Self::is_automated_run(st)
                {
                    if let Err(err) = Self::perform_save_to_slot(st, SaveSlotId::Autosave) {
                        godot_error!("pause autosave failed: {err}");
                    }
                    Self::open_escape_menu(st);
                }
            }
            if lifecycle.go_back_requested {
                if st.controls_menu.is_visible() {
                    Self::set_controls_menu_visible(st, false);
                } else if st.elevator_picker.is_open() {
                    Self::apply_elevator_picker_action(st, ElevatorPickerAction::Close);
                } else if st.wardrobe.is_visible() {
                    st.wardrobe.set_visible(false, &st.ferret.gear, &st.input);
                    Self::sync_mouse_capture(st, false);
                } else if st.activity_journal.is_visible() {
                    Self::apply_journal_action(st, JournalAction::Close);
                } else if st.hud.map_visible {
                    st.hud.set_map_visible(false);
                    Self::sync_mouse_capture(st, false);
                } else if !st.menus.is_open() {
                    Self::open_escape_menu(st);
                }
                st.input.suppress_currently_held_actions();
            }
        }

        // Clear transient held inputs & active touches on OS window focus-out without
        // re-entrant `on_notification` `bind_mut()` borrowing hazards.
        if !st.is_headless_display {
            let focused = DisplayServer::singleton().window_is_focused();
            if st.was_window_focused && !focused {
                st.input.clear_transient_inputs();
                st.touch_controls.reset_touches();
            }
            st.was_window_focused = focused;
        }

        // Sync on-screen mobile touch controls & feed virtual stick/look/actions before polling input.
        Self::mp_poll_and_dispatch(st, dt, &host);
        let modal_was_open = Self::is_modal_open(st);
        let vp_size = host
            .get_viewport()
            .map(|vp| vp.get_visible_rect().size)
            .filter(|sz| sz.x > 1.0 && sz.y > 1.0)
            .unwrap_or(Vector2::new(1280.0, 720.0));
        let touch_ctx = TouchControlsContext {
            has_equipped_gear: st.ferret.gear.equipped_count() > 0,
            can_detonate_splatiens: st.ability_vfx.active_splatien_count() > 0,
            event_active: st.activities.active_challenge().is_some()
                || st.activities.active_race().is_some(),
            is_ragdoll: st.ferret.is_ragdolled(),
            any_modal_open: modal_was_open || st.input.is_capturing(),
        };
        st.touch_controls.sync_and_feed(
            dt,
            vp_size,
            st.input.should_show_touch_controls(),
            touch_ctx,
            &mut st.input,
        );
        st.hud.set_touch_controls_visible(st.touch_controls.is_visible());

        // Canonical remappable input polling + UI navigation pulses.
        let snap = st.input.step_physics(dt);
        let ui_nav = if st.menus.is_text_input_focused() {
            UiNavState {
                cancel: snap.just_pressed(GameAction::PauseBack),
                ..UiNavState::default()
            }
        } else {
            st.input.poll_ui_nav(dt, &snap)
        };
        Self::drain_input_notices(st);

        if !st.input.is_capturing() && st.menus.is_open() {
            st.input.sync_gear_hotkeys_held();
            if st.menus.screen() == crate::game::GameMenuScreen::EscapeMenu
                && snap.just_pressed(GameAction::PauseMenu)
            {
                Self::apply_menu_command(st, MenuCommand::ResumeGameplay, &host);
                st.input.suppress_currently_held_actions();
                Self::sync_touch_overlay(st);
                return;
            }
            if let Some(cmd) = st.menus.handle_nav(
                &ui_nav,
                &mut st.settings,
                &mut st.input,
                &st.save_summaries,
            ) {
                Self::apply_menu_command(st, cmd, &host);
                if !st.menus.is_open() {
                    st.input.suppress_currently_held_actions();
                }
                Self::sync_touch_overlay(st);
            }
            if st.multiplayer.is_connected_or_hosting() {
                Self::mp_step_physics_outgoing(st, dt, false, false);
            }
            return;
        }

        if !st.input.is_capturing() && st.controls_return_target.is_some() {
            st.input.sync_gear_hotkeys_held();
            if st.controls_menu.is_visible() {
                if let Some(action) = st.controls_menu.handle_nav(&ui_nav, &mut st.input) {
                    Self::apply_controls_menu_action(st, action);
                    if !st.controls_menu.is_visible() {
                        st.input.suppress_currently_held_actions();
                    }
                } else if snap.just_pressed(GameAction::PauseBack) {
                    Self::set_controls_menu_visible(st, false);
                    st.input.suppress_currently_held_actions();
                }
            }
            Self::sync_touch_overlay(st);
            if st.multiplayer.is_connected_or_hosting() {
                Self::mp_step_physics_outgoing(st, dt, false, false);
            }
            return;
        }

        if !st.input.is_capturing() {
            // Canonical Pause / Escape Menu ([P / Start / Touch Pause]).
            if snap.just_pressed(GameAction::PauseMenu) {
                Self::open_escape_menu(st);
                st.input.suppress_currently_held_actions();
                Self::sync_touch_overlay(st);
                return;
            }
            // Toggle Controls & Remapping menu ([K / F1]) — mutually exclusive with other modals.
            if snap.just_pressed(GameAction::ToggleControls) {
                let show = !st.controls_menu.is_visible();
                Self::set_controls_menu_visible(st, show);
                if !show {
                    st.input.suppress_currently_held_actions();
                }
            }
            // Toggle Master Map ([M / Back]) — mutually exclusive with other modals
            if snap.just_pressed(GameAction::ToggleMap) {
                let show = !st.hud.map_visible;
                if show {
                    Self::close_all_modals(st);
                } else {
                    st.input.suppress_currently_held_actions();
                }
                st.hud.set_map_visible(show);
                Self::sync_mouse_capture(st, show);
            }
            // Toggle Activities, Challenges & Tasks Journal ([J / D-Down])
            if snap.just_pressed(GameAction::ToggleJournal) {
                let show = !st.activity_journal.is_visible();
                if show {
                    Self::close_all_modals(st);
                } else {
                    st.input.suppress_currently_held_actions();
                }
                st.activity_journal.set_visible(show);
                if show {
                    st.activity_journal.refresh(&st.activities, &st.input);
                }
                Self::sync_mouse_capture(st, show);
            }
            // Toggle Wearables Library & Live Ability Studio ([I / D-Up])
            if snap.just_pressed(GameAction::ToggleWardrobe) {
                let show = !st.wardrobe.is_visible();
                if show {
                    Self::close_all_modals(st);
                } else {
                    st.input.suppress_currently_held_actions();
                }
                st.wardrobe.set_visible(show, &st.ferret.gear, &st.input);
                Self::sync_mouse_capture(st, show);
            }

            // Route keyboard/gamepad UI navigation to the active modal, else handle Pause/Back.
            if st.controls_menu.is_visible() {
                if let Some(action) = st.controls_menu.handle_nav(&ui_nav, &mut st.input) {
                    Self::apply_controls_menu_action(st, action);
                    if !st.controls_menu.is_visible() {
                        st.input.suppress_currently_held_actions();
                    }
                } else if snap.just_pressed(GameAction::PauseBack) {
                    Self::set_controls_menu_visible(st, false);
                    st.input.suppress_currently_held_actions();
                }
            } else if st.elevator_picker.is_open() {
                if let Some(action) = st.elevator_picker.poll(dt, &st.input, &snap, &ui_nav) {
                    Self::apply_elevator_picker_action(st, action);
                    st.input.suppress_currently_held_actions();
                }
            } else if st.wardrobe.is_visible() {
                if let Some(action) = st.wardrobe.handle_nav(&ui_nav, &st.ferret.gear) {
                    Self::apply_wardrobe_action(st, action);
                    if !st.wardrobe.is_visible() {
                        st.input.suppress_currently_held_actions();
                    }
                }
            } else if st.activity_journal.is_visible() {
                if let Some(action) = st.activity_journal.handle_nav(&ui_nav) {
                    Self::apply_journal_action(st, action);
                    if !st.activity_journal.is_visible() {
                        st.input.suppress_currently_held_actions();
                    }
                }
            } else if st.hud.map_visible {
                if let Some(action) = st.hud.handle_map_nav(&ui_nav) {
                    match action {
                        MapNavAction::Teleport(lm) => {
                            st.pending_teleport = Some(lm);
                            st.hud.set_map_visible(false);
                            Self::sync_mouse_capture(st, false);
                        }
                        MapNavAction::TeleportPos(pos) => {
                            st.pending_teleport_pos = Some(pos);
                            st.hud.set_map_visible(false);
                            Self::sync_mouse_capture(st, false);
                        }
                        MapNavAction::Close => {
                            st.hud.set_map_visible(false);
                            Self::sync_mouse_capture(st, false);
                        }
                    }
                    st.input.suppress_currently_held_actions();
                }
            } else if snap.just_pressed(GameAction::PauseBack)
                && st.input.active_device() == InputDeviceKind::KeyboardMouse
            {
                Self::open_escape_menu(st);
                st.input.suppress_currently_held_actions();
            }
        }

        // Cancel active Timed Challenge or Sprint Race
        if !st.input.is_capturing()
            && !modal_was_open
            && !Self::is_modal_open(st)
            && snap.just_pressed(GameAction::CancelEvent)
            && st.activities.cancel_active().is_some()
        {
            Self::process_activity_notifications(st);
        }

        if let Some(peer_id) = st.hud.poll_map_friend_click() {
            Self::mp_warp_to_peer(st, peer_id);
            st.hud.set_map_visible(false);
            Self::sync_mouse_capture(st, false);
            st.input.suppress_currently_held_actions();
        } else if let Some(map_action) = st.hud.poll_map_click() {
            match map_action {
                MapNavAction::Teleport(lm) => st.pending_teleport = Some(lm),
                MapNavAction::TeleportPos(pos) => st.pending_teleport_pos = Some(pos),
                MapNavAction::Close => {}
            }
            st.hud.set_map_visible(false);
            Self::sync_mouse_capture(st, false);
            st.input.suppress_currently_held_actions();
        }
        if let Some(action) = st.activity_journal.poll_actions() {
            Self::apply_journal_action(st, action);
            if !st.activity_journal.is_visible() {
                st.input.suppress_currently_held_actions();
            }
        }
        if let Some(lm) = st.pending_teleport.take() {
            Self::teleport_to_landmark(st, lm, false);
        }
        if let Some(pos) = st.pending_teleport_pos.take() {
            Self::teleport_to_exact_or_dry_pos(st, pos);
        }

        Self::sync_touch_overlay(st);
        let modal_open = modal_was_open || Self::is_modal_open(st) || st.input.is_capturing();

        // Gear hotkeys [1]-[7]
        if !modal_open {
            let gear_edges = st.input.poll_gear_hotkeys();
            for (gi, &pressed) in gear_edges.iter().enumerate().take(GEAR_HOTKEY_COUNT) {
                if pressed && let Some(&gk) = GearKind::ALL.get(gi) {
                    st.ferret.gear.toggle(gk);
                    Self::cancel_unequipped_abilities(st);
                    st.ferret.refresh_gear_visuals();
                    st.audio.play(SfxKind::Dook, 0.25, -8.0);
                    st.activities.on_gear_toggled();
                    Self::process_activity_notifications(st);
                    st.hud.mark_dirty();
                }
            }

            // Camera zoom actions (mouse wheel or stick-click preset cycle)
            if snap.just_pressed(GameAction::CameraZoomIn) {
                st.camera.add_zoom(-0.8);
            }
            if snap.just_pressed(GameAction::CameraZoomOut) {
                st.camera.add_zoom(0.8);
            }
            if snap.just_pressed(GameAction::CameraZoomCycle) {
                st.camera.cycle_zoom_preset();
            }

            // Analog right-stick orbit camera look
            if snap.look_x.abs() > 0.0 || snap.look_y.abs() > 0.0 {
                let s = st.input.profile.settings;
                st.camera.add_stick_look(
                    Vector2::new(snap.look_x, snap.look_y),
                    dt,
                    s.look_sensitivity,
                    s.invert_look_x,
                    s.invert_look_y,
                );
                st.camera
                    .notify_look_input(snap.look_x.hypot(snap.look_y).clamp(0.0, 1.0));
            }

            // Touch-drag orbit camera look (delta-scaled like mouse look, respecting sensitivity & invert)
            if snap.touch_look_dx_px.abs() > 0.0 || snap.touch_look_dy_px.abs() > 0.0 {
                let s = st.input.profile.settings;
                let mut rel =
                    Vector2::new(snap.touch_look_dx_px, snap.touch_look_dy_px) * s.look_sensitivity;
                if s.invert_look_x {
                    rel.x = -rel.x;
                }
                if s.invert_look_y {
                    rel.y = -rel.y;
                }
                st.camera.add_mouse_look(rel);
                st.camera
                    .notify_look_input((rel.length() / 40.0).clamp(0.0, 1.0));
            }

            // Trigger active wearable ability and hold-to-detonate planted Splatiens.
            if snap.just_pressed(GameAction::WearableAbility) {
                Self::trigger_gear_ability(st, &host);
            }
            if snap.held(GameAction::WearableAbility) {
                st.v_hold_secs += dt;
                if !st.v_hold_detonated
                    && st.v_hold_secs >= V_HOLD_DETONATE_SECS
                    && st.ability_vfx.active_splatien_count() > 0
                {
                    Self::detonate_splatiens(st);
                    st.input.trigger_rumble(0.6, 0.85, 0.22);
                    st.v_hold_detonated = true;
                }
            } else {
                st.v_hold_secs = 0.0;
                st.v_hold_detonated = false;
            }
            // Remote-detonate all planted Splatiens.
            if snap.just_pressed(GameAction::DetonateSplatiens) {
                Self::detonate_splatiens(st);
                st.input.trigger_rumble(0.5, 0.8, 0.2);
            }
            // Cycle active wearable ability among equipped slots.
            if snap.just_pressed(GameAction::CycleAbility)
                && st.ferret.gear.cycle_active_ability().is_some()
            {
                st.audio.play(SfxKind::ActivityChime, 0.22, -6.5);
                st.hud.mark_dirty();
            }

            // Reset upright / respawn at current landmark.
            if snap.just_pressed(GameAction::Respawn) {
                Self::teleport_to_landmark(st, st.nearest_landmark, false);
            }

            // Ragdoll toggle.
            if snap.just_pressed(GameAction::Ragdoll) {
                if st.ferret.is_ragdolled() {
                    st.ferret.recover_from_ragdoll();
                } else {
                    let fwd = st.ferret.forward();
                    Self::enter_ragdoll_clean(st, fwd * 8.0 + Vector3::new(0.0, 5.5, 0.0));
                    st.audio.play(SfxKind::NpcYelp, 0.35, -7.0);
                    st.input.trigger_rumble(0.35, 0.65, 0.16);
                    st.chaos
                        .award_stunt("FLOP MODE!", 35, Some(st.nearest_landmark));
                }
            }

            let on_trick_ride = st
                .ferret
                .mounted_vehicle_idx
                .is_some_and(|i| st.vehicles.is_trick_ride_idx(i));
            // Interact / Start Activity / Bite / Ride / Trigger gag.
            if snap.just_pressed(GameAction::Interact) {
                Self::trigger_interact(st);
                st.input.trigger_rumble(0.2, 0.0, 0.08);
            }
            // Ladle Smack / Headbutt / Throw — suppressed on trick rides where Attack triggers Tailwhip.
            if snap.just_pressed(GameAction::Attack) && !on_trick_ride {
                Self::trigger_attack(st);
                st.input.trigger_rumble(0.35, 0.55, 0.12);
            }
            // Dook! War Dance — suppressed on trick rides where Dook triggers No-Hander.
            if snap.just_pressed(GameAction::Dook) && !on_trick_ride {
                Self::trigger_dook(st);
                st.input.trigger_rumble(0.25, 0.15, 0.1);
            }
            // Fast-travel to next landmark for quick exploration.
            if snap.just_pressed(GameAction::NextLandmark) {
                let next_idx = (st.nearest_landmark as usize + 1) % LandmarkId::COUNT;
                if let Some(next_lm) = LandmarkId::from_index(next_idx) {
                    Self::teleport_to_landmark(st, next_lm, false);
                }
            }
        }

        if modal_open {
            st.v_hold_secs = 0.0;
            st.v_hold_detonated = false;
            st.input.sync_gear_hotkeys_held();
        }

        // Gather movement input relative to camera (or scripted debug override for headless checks).
        let queued_whip = std::mem::take(&mut st.queued_tailwhip);
        let (move_world, sprint, jump_just, jump_held, crouch, mz, mx, handbrake, trick_input) =
            if let Some(dbg) = st.debug_input.as_mut() {
                let jj = dbg.jump_just;
                dbg.jump_just = false;
                let mut mw = Vector3::new(dbg.move_x, 0.0, dbg.move_z);
                if mw.length_squared() > 1.0 {
                    mw = mw.normalized();
                }
                let mut ti = if dbg.trick_mode {
                    dbg.trick_input
                } else {
                    TrickInput {
                        throttle: dbg.throttle,
                        steer: dbg.steer,
                        hop_held: dbg.handbrake,
                        ..TrickInput::default()
                    }
                };
                if dbg.trick_mode {
                    dbg.trick_input.hop_just_pressed = false;
                    dbg.trick_input.hop_just_released = false;
                    dbg.trick_input.barspin_just_pressed = false;
                    dbg.trick_input.tailwhip_just_pressed = false;
                    dbg.trick_input.no_hander_just_pressed = false;
                    ti.tailwhip_just_pressed |= queued_whip;
                }
                (
                    mw,
                    dbg.sprint,
                    jj,
                    dbg.jump_held,
                    dbg.crouch,
                    if dbg.trick_mode {
                        ti.throttle
                    } else {
                        dbg.throttle
                    },
                    if dbg.trick_mode { ti.steer } else { dbg.steer },
                    dbg.handbrake,
                    ti,
                )
            } else {
                let mx = if modal_open { 0.0 } else { snap.move_x };
                let mz = if modal_open { 0.0 } else { -snap.move_z };
                let cam_fwd = st.camera.basis_forward_flat();
                let cam_right = st.camera.basis_right_flat();
                let mut move_world = cam_fwd * mz + cam_right * mx;
                if move_world.length_squared() > 1.0 {
                    move_world = move_world.normalized();
                }
                let sprint = !modal_open && snap.held(GameAction::Sprint);
                let crouch = !modal_open && snap.held(GameAction::Crouch);
                let jump_just = !modal_open && snap.just_pressed(GameAction::Jump);
                let jump_held = !modal_open && snap.held(GameAction::Jump);
                let hop_just_released = !modal_open && snap.just_released(GameAction::Jump);
                let handbrake = jump_held && st.ferret.mounted_vehicle_idx.is_some();
                let ti = TrickInput {
                    throttle: mz,
                    steer: mx,
                    hop_held: jump_held,
                    hop_just_pressed: jump_just,
                    hop_just_released,
                    sprint_boost: sprint,
                    barspin_just_pressed: !modal_open && snap.just_pressed(GameAction::Sprint),
                    manual_or_style_held: crouch,
                    tailwhip_just_pressed: !modal_open
                        && (snap.just_pressed(GameAction::Attack) || queued_whip),
                    no_hander_just_pressed: !modal_open && snap.just_pressed(GameAction::Dook),
                };
                (
                    move_world, sprint, jump_just, jump_held, crouch, mz, mx, handbrake, ti,
                )
            };

        if jump_just && st.ferret.is_ragdolled() {
            st.ferret.recover_from_ragdoll();
        }

        Self::step_simulation(
            st,
            dt,
            move_world,
            sprint,
            jump_just,
            jump_held,
            crouch,
            mz,
            mx,
            handbrake,
            trick_input,
            &host,
        );
        Self::mp_step_physics_outgoing(st, dt, sprint, jump_held);
    }
}

#[godot_api]
impl FrizzyFoeGame {
    /// Teleport the ferret to a landmark by its canonical `snake_case` slug (used by headless verification scripts).
    #[func]
    fn teleport_to_landmark_slug(&mut self, slug: GString) -> bool {
        let target = slug.to_string();
        let Some(lm) = LandmarkId::ALL
            .iter()
            .copied()
            .find(|id| id.slug() == target)
        else {
            return false;
        };
        let Some(st) = &mut self.state else {
            return false;
        };
        Self::teleport_to_landmark(st, lm, false);
        true
    }

    /// Override ferret locomotion input for deterministic headless verification via real `step_simulation`.
    #[func]
    fn debug_set_ferret_input(
        &mut self,
        move_x: f32,
        move_z: f32,
        sprint: bool,
        jump_just: bool,
        jump_held: bool,
        crouch: bool,
    ) {
        if let Some(st) = &mut self.state {
            st.debug_input = Some(DebugInputOverride {
                move_x,
                move_z,
                sprint,
                jump_just,
                jump_held,
                crouch,
                ..DebugInputOverride::default()
            });
        }
    }

    /// Override vehicle driving input for deterministic headless verification via real `step_simulation`.
    #[func]
    fn debug_set_vehicle_input(&mut self, throttle: f32, steer: f32, handbrake: bool) {
        if let Some(st) = &mut self.state {
            st.debug_input = Some(DebugInputOverride {
                throttle,
                steer,
                handbrake,
                ..DebugInputOverride::default()
            });
        }
    }

    /// Clear any scripted verification input override.
    #[func]
    fn debug_clear_input(&mut self) {
        if let Some(st) = &mut self.state {
            st.debug_input = None;
        }
    }

    /// Snapshot live ferret/mount physics state for headless verification assertions.
    #[func]
    fn debug_ferret_state(&self) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let Some(st) = &self.state else {
            return dict;
        };
        let vel = if st.ferret.mounted_vehicle_idx.is_some() {
            st.last_rider_vel
        } else {
            st.ferret.velocity
        };
        dict.set("pos", st.ferret.pos());
        dict.set("vel", vel);
        dict.set("is_ragdolled", st.ferret.is_ragdolled());
        dict.set("ragdoll_speed_mps", st.ferret.ragdoll_speed_mps());
        dict.set(
            "grabbed_prop_idx",
            st.ferret.grabbed_prop_idx.map(|i| i as i64).unwrap_or(-1),
        );
        dict.set(
            "grabbed_npc_id",
            st.ferret.grabbed_npc_id.map(|id| id as i64).unwrap_or(-1),
        );
        dict.set(
            "mounted_vehicle_idx",
            st.ferret
                .mounted_vehicle_idx
                .map(|i| i as i64)
                .unwrap_or(-1),
        );
        dict.set("in_water", st.ferret.in_water);
        dict.set("is_underwater", st.ferret.is_underwater);
        dict.set("water_depth_m", st.ferret.water_depth_m as f64);
        dict.set("water_surface_y_m", st.ferret.water_surface_y_m as f64);
        let water_kind_str = match st.ferret.water_body_kind {
            WaterBodyKind::None => "none",
            WaterBodyKind::Ocean => "ocean",
            WaterBodyKind::River => "river",
            WaterBodyKind::Pond => "pond",
        };
        dict.set("water_body_kind", water_kind_str);
        dict.set(
            "camera_underwater_factor",
            st.underwater.underwater_factor() as f64,
        );
        dict
    }

    /// Launch the ferret into 5-body Jolt ragdoll mode with the requested impulse vector.
    #[func]
    fn debug_enter_ferret_ragdoll(&mut self, vx: f32, vy: f32, vz: f32) {
        if let Some(st) = &mut self.state {
            Self::enter_ragdoll_clean(st, Vector3::new(vx, vy, vz));
        }
    }

    /// Recover the ferret from 5-body ragdoll mode back to standing `CharacterBody3D`.
    #[func]
    fn debug_recover_ferret_ragdoll(&mut self) {
        if let Some(st) = &mut self.state {
            st.ferret.recover_from_ragdoll();
        }
    }

    /// Run the canonical `[E]` interact action (dismount/drop/beacon/gag/mount/grab).
    #[func]
    fn debug_trigger_interact(&mut self) {
        if let Some(st) = &mut self.state {
            Self::trigger_interact(st);
        }
    }

    /// Run the canonical `[F]` attack/throw action.
    #[func]
    fn debug_trigger_attack(&mut self) {
        if let Some(st) = &mut self.state {
            Self::trigger_attack(st);
        }
    }

    /// Grab the nearest live prop within `max_dist_m`, syncing `grabbed_prop_idx` and `grabbed_prop_rid`.
    #[func]
    fn debug_grab_nearest_prop(
        &mut self,
        max_dist_m: f32,
    ) -> Option<Gd<godot::classes::RigidBody3D>> {
        let st = self.state.as_mut()?;
        let fpos = st.ferret.pos();
        let (pidx, _, _) = st.props.find_nearest_prop(fpos, max_dist_m)?;
        Self::release_grabbed_npc(st);
        st.ferret.grabbed_prop_idx = Some(pidx);
        st.ferret.grabbed_prop_rid = st.props.prop_rid(pidx);
        Self::record_grabbed_prop_story(st, pidx);
        st.props.props.get(pidx).map(|p| p.body.clone())
    }

    /// Teleport the ferret directly to world `(x, z)` on dry ground (headless verification helper).
    #[func]
    fn debug_teleport_to_xz(&mut self, x: f32, z: f32) {
        if let Some(st) = &mut self.state {
            Self::teleport_to_world_pos(st, Vector3::new(x, 0.0, z), true);
        }
    }

    /// Teleport the ferret directly to exact world `(x, y, z)` without clamping `y` to terrain
    /// (used for vertical multi-floor interior streaming checks inside towers).
    #[func]
    fn debug_teleport_to_xyz(&mut self, x: f32, y: f32, z: f32) {
        if !x.is_finite() || !y.is_finite() || !z.is_finite() {
            godot_error!("debug_teleport_to_xyz received non-finite coordinates ({x}, {y}, {z})");
            return;
        }
        if let Some(st) = &mut self.state {
            let ferret_yaw = st.ferret.yaw;
            let cam_yaw = st.camera.yaw;
            Self::apply_world_teleport(st, Vector3::new(x, y, z), ferret_yaw, cam_yaw, None, true);
        }
    }

    /// Exact 3D teleport alias without clamping above `SEA_LEVEL` (for underwater staging & captures).
    #[func]
    fn debug_teleport_to_pos(&mut self, x: f32, y: f32, z: f32) {
        self.debug_teleport_to_xyz(x, y, z);
    }

    /// Return live diagnostic state of the elevator runtime and nearest active shaft.
    #[func]
    fn debug_get_elevator_state(&self) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let Some(st) = &self.state else {
            return dict;
        };
        let fpos = st.ferret.pos();
        let snap = st
            .elevators
            .debug_snapshot(fpos, st.streamer.building_streamer());
        dict.set("registered_count", snap.registered_count);
        dict.set("active_count", snap.active_count);
        dict.set("nearest_slug", snap.nearest_slug.as_str());
        dict.set("cab_floor", snap.cab_floor);
        dict.set("target_floor", snap.target_floor);
        dict.set("floor_count", snap.floor_count);
        dict.set("phase", snap.phase);
        dict.set("door_open_frac", snap.door_open_frac);
        dict.set("cab_world_pos", snap.cab_world_pos);
        dict.set("call_world_pos", snap.call_world_pos);
        dict.set("ferret_inside", snap.ferret_inside);
        dict.set("picker_open", st.elevator_picker.is_open());
        dict.set(
            "hoistway_door_open_at_ferret_floor",
            snap.hoistway_door_open_at_ferret_floor,
        );
        dict
    }

    /// Call the nearest active elevator to the ferret's current floor using the canonical controller.
    #[func]
    fn debug_elevator_call_at_ferret(&mut self) -> bool {
        let Some(st) = &mut self.state else {
            return false;
        };
        let fpos = st.ferret.pos();
        let called = st
            .elevators
            .debug_call_at_ferret(fpos, st.streamer.building_streamer());
        if called {
            st.audio.play(SfxKind::ElevatorButton, 0.0, -6.0);
        }
        called
    }

    /// Command the elevator cab containing the ferret to travel to `floor_idx`.
    #[func]
    fn debug_elevator_select_floor(&mut self, floor_idx: i32) -> bool {
        if floor_idx < 0 {
            return false;
        }
        let Some(st) = &mut self.state else {
            return false;
        };
        let fpos = st.ferret.pos();
        let selected = st.elevators.debug_select_floor_at_ferret(
            floor_idx as usize,
            fpos,
            st.streamer.building_streamer(),
        );
        if selected {
            st.audio.play(SfxKind::ElevatorButton, 0.0, -6.0);
        }
        selected
    }

    /// Position the ferret within bite reach facing the nearest biteable NPC and return its stable ID (`-1` if none).
    #[func]
    fn debug_teleport_near_biteable_npc(&mut self, max_dist_m: f32, stand_offset_m: f32) -> i64 {
        let Some(st) = &mut self.state else {
            return -1;
        };
        let fpos = st.ferret.pos();
        let Some(target) = st.npcs.find_nearest_biteable_npc(fpos, max_dist_m) else {
            return -1;
        };
        let Some(npc_pos) = st.npcs.npc_current_pos(target.id) else {
            return -1;
        };
        Self::clear_grabs(st);
        let mut from_npc = Vector3::new(fpos.x - npc_pos.x, 0.0, fpos.z - npc_pos.z);
        if from_npc.length_squared() < 1e-4 {
            from_npc = Vector3::new(0.0, 0.0, 1.0);
        } else {
            from_npc = from_npc.normalized();
        }
        let offset = stand_offset_m.clamp(0.75, NPC_BITE_RADIUS_M - 0.3);
        let stand_x = npc_pos.x + from_npc.x * offset;
        let stand_z = npc_pos.z + from_npc.z * offset;
        let stand_y = npc_pos.y.max(st.map.height(stand_x, stand_z)) + 0.15;
        let yaw_to_npc = (-from_npc.x).atan2(-from_npc.z);
        st.ferret
            .teleport(Vector3::new(stand_x, stand_y, stand_z), yaw_to_npc);
        target.id as i64
    }

    /// Snapshot live NPC position, ragdoll status, and skinned visual visibility for headless tests.
    #[func]
    fn debug_npc_state(&self, npc_id: i64) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let Some(st) = &self.state else {
            dict.set("exists", false);
            return dict;
        };
        if npc_id < 0 {
            dict.set("exists", false);
            return dict;
        }
        let id = npc_id as u64;
        let Some(pos) = st.npcs.npc_current_pos(id) else {
            dict.set("exists", false);
            return dict;
        };
        let is_chicken = st
            .npcs
            .npc_index_by_id(id)
            .is_some_and(|idx| st.npcs.npcs[idx].person_kind.is_none());
        let label = st
            .npcs
            .npc_index_by_id(id)
            .map_or("Unknown", |idx| st.npcs.npcs[idx].display_label());
        dict.set("exists", true);
        dict.set("pos", pos);
        dict.set("is_ragdolled", st.npcs.npc_is_ragdolled(id));
        dict.set("visual_visible", st.npcs.npc_visual_visible(id));
        dict.set("is_chicken", is_chicken);
        dict.set("label", label);
        dict
    }

    /// Trigger a coordinated 7-body ragdoll launch on NPCs within `max_dist_m` of the ferret.
    #[func]
    fn debug_trigger_nearest_npc_ragdoll(&mut self, max_dist_m: f32, power: f32) -> bool {
        let Some(st) = &mut self.state else {
            return false;
        };
        let fpos = st.ferret.pos();
        let hits = st.npcs.trigger_ragdoll_in_radius(fpos, max_dist_m, power);
        !hits.is_empty()
    }

    /// Mount the nearest rideable vehicle within `max_dist_m` (used by headless vehicle drive verification).
    #[func]
    fn debug_mount_nearest_vehicle(&mut self, max_dist_m: f32) -> bool {
        let Some(st) = &mut self.state else {
            return false;
        };
        let fpos = st.ferret.pos();
        let Some((vidx, _, _)) = st.vehicles.find_nearest(fpos, max_dist_m) else {
            return false;
        };
        Self::clear_grabs(st);
        st.ferret.recover_from_ragdoll();
        st.ferret.set_mounted_vehicle(Some(vidx));
        st.prev_vehicle_pos = None;
        st.last_rider_vel = Vector3::ZERO;
        st.last_mounted_is_trick_ride = st.vehicles.is_trick_ride_idx(vidx);
        st.last_trick_in_air = false;
        st.last_trick_combo_count = 0;
        st.last_trick_hint = None;
        true
    }

    /// Mount the nearest vehicle whose label matches `label` (e.g., `"Trick Scooter"`, `"BMX Bike"`).
    #[func]
    fn debug_mount_vehicle_by_label(&mut self, label: GString) -> bool {
        let target = label.to_string();
        let Some(st) = &mut self.state else {
            return false;
        };
        let fpos = st.ferret.pos();
        let Some(vidx) = st.vehicles.find_nearest_index_by_label(fpos, &target) else {
            return false;
        };
        Self::clear_grabs(st);
        st.ferret.recover_from_ragdoll();
        st.ferret.set_mounted_vehicle(Some(vidx));
        st.prev_vehicle_pos = None;
        st.last_rider_vel = Vector3::ZERO;
        st.last_mounted_is_trick_ride = st.vehicles.is_trick_ride_idx(vidx);
        st.last_trick_in_air = false;
        st.last_trick_combo_count = 0;
        st.last_trick_hint = None;
        true
    }

    /// Override trick-ride input for deterministic headless verification via real `step_simulation`.
    #[func]
    #[allow(clippy::too_many_arguments)]
    fn debug_set_trick_input(
        &mut self,
        throttle: f32,
        steer: f32,
        hop_held: bool,
        hop_just: bool,
        hop_released: bool,
        boost: bool,
        barspin_just: bool,
        manual_style: bool,
        tailwhip_just: bool,
        no_hander_just: bool,
    ) {
        if let Some(st) = &mut self.state {
            st.debug_input = Some(DebugInputOverride {
                throttle,
                steer,
                trick_mode: true,
                trick_input: TrickInput {
                    throttle,
                    steer,
                    hop_held,
                    hop_just_pressed: hop_just,
                    hop_just_released: hop_released,
                    sprint_boost: boost,
                    barspin_just_pressed: barspin_just,
                    manual_or_style_held: manual_style,
                    tailwhip_just_pressed: tailwhip_just,
                    no_hander_just_pressed: no_hander_just,
                },
                ..DebugInputOverride::default()
            });
        }
    }

    /// Snapshot live mounted vehicle collider, trick state, score, and rider transform.
    #[func]
    fn debug_vehicle_state(&self) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let Some(st) = &self.state else {
            return dict;
        };
        if let Some(vidx) = st.ferret.mounted_vehicle_idx
            && let Some(info) = st.vehicles.vehicle_debug_info(vidx)
        {
            dict.set("collider_class", info.node_class);
            dict.set("collision_layer", info.collision_layer as i64);
            dict.set("pos", info.pos);
            dict.set("rot", info.rot);
            dict.set("speed", info.speed as f64);
            dict.set("label", info.label);
        } else {
            dict.set("collider_class", "");
            dict.set("collision_layer", 0_i64);
            dict.set("pos", Vector3::ZERO);
            dict.set("rot", Vector3::ZERO);
            dict.set("speed", 0.0_f64);
            dict.set("label", "");
        }
        dict.set("in_air", st.last_trick_in_air);
        dict.set("trick_combo_count", st.last_trick_combo_count as i64);
        dict.set("total_score", st.chaos.total_score as i64);
        dict.set("rider_pos", st.ferret.pos());
        dict.set("rider_rot", st.ferret.body.get_rotation());
        dict.set("ferret_col_disabled", st.ferret.col_shape.is_disabled());
        dict
    }

    /// Open or close the Wearables Library & Live Ability Studio overlay for headless verification.
    #[func]
    fn debug_set_wardrobe_visible(&mut self, visible: bool) {
        let Some(st) = &mut self.state else {
            return;
        };
        if visible {
            st.hud.set_map_visible(false);
            st.activity_journal.set_visible(false);
            st.controls_menu.set_visible(false, &st.input);
        }
        st.wardrobe.set_visible(visible, &st.ferret.gear, &st.input);
        st.hud.mark_dirty();
    }

    /// Select wearable `index` (`0..100`) in the Wardrobe overlay and return its live preview metadata.
    #[func]
    fn debug_wardrobe_select_index(&mut self, index: i64) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let Some(st) = &mut self.state else {
            dict.set("ok", false);
            return dict;
        };
        let Some(kind) = usize::try_from(index).ok().and_then(GearKind::from_index) else {
            dict.set("ok", false);
            return dict;
        };
        st.wardrobe.select_kind(kind, &st.ferret.gear);
        let spec = kind.spec();
        dict.set("ok", true);
        dict.set("index", kind as i64);
        dict.set("name", spec.name);
        dict.set("slot", spec.slot.name());
        dict.set("ability_name", spec.ability_name);
        dict.set("phase_label", st.wardrobe.preview_phase_label());
        dict.set("preview_time_secs", st.wardrobe.preview_time_secs() as f64);
        dict.set("visible", st.wardrobe.is_visible());
        dict
    }

    /// Advance the Wardrobe's live ability preview simulator by `dt` seconds (substepping at `<= 60 Hz`)
    /// and return the current preview state.
    #[func]
    fn debug_wardrobe_step_preview(&mut self, dt: f32) -> VarDictionary {
        const DEBUG_PREVIEW_SUBSTEP_SECS: f32 = 1.0 / 60.0;
        const DEBUG_PREVIEW_MAX_STEP_SECS: f32 = 10.0;

        let mut dict = VarDictionary::new();
        let Some(st) = &mut self.state else {
            return dict;
        };
        let mut remaining = if dt.is_finite() {
            dt.clamp(0.0, DEBUG_PREVIEW_MAX_STEP_SECS)
        } else {
            0.0
        };
        if remaining <= 0.0 {
            if let Some(action) = st.wardrobe.step_and_poll(0.0, &st.ferret.gear, &st.input) {
                Self::apply_wardrobe_action(st, action);
            }
        } else {
            while remaining > 0.0 {
                let step = remaining.min(DEBUG_PREVIEW_SUBSTEP_SECS);
                remaining -= step;
                if let Some(action) = st.wardrobe.step_and_poll(step, &st.ferret.gear, &st.input) {
                    Self::apply_wardrobe_action(st, action);
                }
            }
        }
        let kind = st.wardrobe.selected_kind();
        dict.set("selected_index", kind as i64);
        dict.set("selected_name", kind.name());
        dict.set("phase_label", st.wardrobe.preview_phase_label());
        dict.set("preview_time_secs", st.wardrobe.preview_time_secs() as f64);
        dict.set("visible", st.wardrobe.is_visible());
        dict
    }

    /// Equip or unequip wearable `index` (`0..100`) directly on the canonical player loadout and sync rig visuals.
    #[func]
    fn debug_equip_gear_index(&mut self, index: i64, equip: bool) -> bool {
        let Some(st) = &mut self.state else {
            return false;
        };
        let Some(kind) = usize::try_from(index).ok().and_then(GearKind::from_index) else {
            return false;
        };
        let changed = if equip {
            st.ferret.gear.equip(kind)
        } else {
            st.ferret.gear.unequip(kind)
        };
        st.ferret.refresh_gear_visuals();
        st.hud.mark_dirty();
        changed
    }

    /// Trigger the currently active `[V]` wearable ability and return its execution summary.
    #[func]
    fn debug_trigger_gear_ability(&mut self) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let host = self.to_gd().upcast::<Node3D>();
        let Some(st) = &mut self.state else {
            dict.set("triggered", false);
            return dict;
        };
        if let Some(act) = Self::trigger_gear_ability(st, &host) {
            dict.set("triggered", true);
            dict.set("kind_index", act.kind as i64);
            dict.set("ability_name", act.ability_name);
            dict.set("cooldown_secs", act.cooldown_secs as f64);
            dict.set("chaos_score", st.chaos.total_score as i64);
        } else {
            dict.set("triggered", false);
            dict.set("kind_index", -1_i64);
            dict.set("ability_name", "");
            dict.set("cooldown_secs", 0.0_f64);
            dict.set("chaos_score", st.chaos.total_score as i64);
        }
        dict
    }

    /// Live telemetry snapshot of multi-floor building interior streaming.
    #[func]
    fn get_building_stream_stats(&self) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let Some(st) = &self.state else {
            dict.set("registered_buildings", 0_i64);
            dict.set("loaded_buildings", 0_i64);
            dict.set("loaded_floors", 0_i64);
            dict.set("cached_floor_scenes", 0_i64);
            dict.set("total_realized_floors", 0_i64);
            dict.set("active_interior_lights", 0_i64);
            return dict;
        };
        let s = st.streamer.building_stream_stats();
        dict.set("registered_buildings", s.registered_buildings as i64);
        dict.set("loaded_buildings", s.loaded_buildings as i64);
        dict.set("loaded_floors", s.loaded_floors as i64);
        dict.set("cached_floor_scenes", s.cached_floor_scenes as i64);
        dict.set("total_realized_floors", s.total_realized_floors as i64);
        dict.set("active_interior_lights", s.active_interior_lights as i64);
        dict
    }

    /// Live telemetry snapshot of cave/secret area interior streaming.
    #[func]
    fn get_cave_stream_stats(&self) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let Some(st) = &self.state else {
            dict.set("registered_caves", 0_i64);
            dict.set("loaded_caves", 0_i64);
            dict.set("cached_scenes", 0_i64);
            dict.set("active_cave_lights", 0_i64);
            return dict;
        };
        let s = st.streamer.cave_stream_stats();
        dict.set("registered_caves", s.registered_caves as i64);
        dict.set("loaded_caves", s.loaded_caves as i64);
        dict.set("cached_scenes", s.cached_scenes as i64);
        dict.set("active_cave_lights", s.active_cave_lights as i64);
        dict
    }

    /// Live snapshot of secret cave & area discovery and relic collection totals.
    #[func]
    fn get_secret_discovery_stats(&self) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let Some(st) = &self.state else {
            dict.set("total_secrets", SECRET_SITE_COUNT as i64);
            dict.set("discovered_count", 0_i64);
            dict.set("cave_systems_discovered", 0_i64);
            dict.set("relics_found_count", 0_i64);
            return dict;
        };
        dict.set("total_secrets", SECRET_SITE_COUNT as i64);
        dict.set(
            "discovered_count",
            st.activities.secrets_discovered_count() as i64,
        );
        dict.set(
            "cave_systems_discovered",
            st.activities.cave_systems_discovered_count() as i64,
        );
        dict.set(
            "relics_found_count",
            st.activities.secret_relics_found_count() as i64,
        );
        dict
    }

    /// Teleport the ferret to the dry entrance landing pad outside secret site `index` (`0..12`).
    #[func]
    fn debug_teleport_to_secret(&mut self, index: i32) -> bool {
        let Ok(idx) = usize::try_from(index) else {
            return false;
        };
        let Some(st) = &mut self.state else {
            return false;
        };
        let Some(site) = st.activities.layout().secrets.get(idx).copied() else {
            return false;
        };
        let yaw = SECRET_SITES[idx].yaw_rad + std::f32::consts::PI;
        let pos = Vector3::new(
            site.fast_travel_pos[0],
            site.fast_travel_pos[1],
            site.fast_travel_pos[2],
        );
        Self::apply_world_teleport(st, pos, yaw, yaw, None, true);
        true
    }

    /// Teleport the ferret directly inside secret site `index`'s discovery chamber (`0..12`).
    #[func]
    fn debug_teleport_inside_secret(&mut self, index: i32) -> bool {
        let Ok(idx) = usize::try_from(index) else {
            return false;
        };
        let Some(st) = &mut self.state else {
            return false;
        };
        let Some(site) = st.activities.layout().secrets.get(idx).copied() else {
            return false;
        };
        let yaw = SECRET_SITES[idx].yaw_rad + std::f32::consts::PI;
        let pos = Vector3::new(
            site.discovery_pos[0],
            site.discovery_pos[1] + 0.65,
            site.discovery_pos[2],
        );
        Self::apply_world_teleport(st, pos, yaw, yaw, None, true);
        true
    }

    /// Teleport the ferret directly onto secret site `index`'s relic pedestal (`0..12`).
    #[func]
    fn debug_teleport_to_secret_relic(&mut self, index: i32) -> bool {
        let Ok(idx) = usize::try_from(index) else {
            return false;
        };
        let Some(st) = &mut self.state else {
            return false;
        };
        let Some(site) = st.activities.layout().secrets.get(idx).copied() else {
            return false;
        };
        let yaw = SECRET_SITES[idx].yaw_rad + std::f32::consts::PI;
        let pos = Vector3::new(site.relic_pos[0], site.relic_pos[1], site.relic_pos[2]);
        Self::apply_world_teleport(st, pos, yaw, yaw, None, true);
        true
    }

    /// Snapshot live wearable loadout slots, active `[V]` ability, cooldown, and stat multipliers.
    #[func]
    fn debug_gear_loadout_state(&self) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let Some(st) = &self.state else {
            return dict;
        };
        let gear = &st.ferret.gear;
        let active = gear.active_ability_gear();
        let cd = active.map_or(0.0, |k| st.ferret.ability_state.cooldown_remaining(k));
        let mask = gear.equipped_mask();
        let mask_lo = mask.lo() as i64;
        let mask_mid = mask.mid() as i64;
        let mask_hi = mask.hi() as i64;
        dict.set("total_count", GearKind::COUNT as i64);
        dict.set("equipped_count", gear.equipped_count() as i64);
        dict.set("equipped_mask", mask_lo);
        dict.set("equipped_mask_lo", mask_lo);
        dict.set("equipped_mask_mid", mask_mid);
        dict.set("equipped_mask_hi", mask_hi);
        dict.set("active_ability_index", active.map_or(-1_i64, |k| k as i64));
        dict.set(
            "active_ability_name",
            active.map_or("", |k| k.spec().ability_name),
        );
        dict.set("active_cooldown_secs", cd as f64);
        dict.set("speed_mult", gear.speed_mult() as f64);
        dict.set("gravity_mult", gear.gravity_mult() as f64);
        dict.set("jump_vel_mult", gear.jump_vel_mult() as f64);
        dict.set("attack_impulse_mult", gear.attack_impulse_mult() as f64);
        dict.set("swim_mult", gear.swim_mult() as f64);
        dict.set("chaos_score_mult", gear.chaos_score_mult() as f64);
        dict.set("dook_radius_mult", gear.dook_radius_mult() as f64);
        dict.set("prop_push_mult", gear.prop_push_mult() as f64);
        dict.set("has_glider", gear.has_glider());
        dict.set("has_bouncy_ragdoll", gear.has_bouncy_ragdoll());
        dict.set("wardrobe_visible", st.wardrobe.is_visible());
        dict
    }

    /// Remote-detonate all currently planted or flying Splatiens and return how many exploded.
    #[func]
    fn debug_detonate_splatiens(&mut self) -> i64 {
        let Some(st) = &mut self.state else {
            return 0;
        };
        Self::detonate_splatiens(st) as i64
    }

    /// Snapshot live time-control dilation, Time Stop deferred queue counts, and active Splatien/Banana pools.
    #[func]
    fn debug_time_control_state(&self) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let Some(st) = &self.state else {
            return dict;
        };
        dict.set(
            "world_time_scale",
            st.ferret.ability_state.world_time_scale() as f64,
        );
        dict.set("is_time_frozen", st.ferret.ability_state.is_time_stopped());
        dict.set("is_time_slowed", st.ferret.ability_state.is_time_slowed());
        dict.set("queued_hits", st.time_stop_queue.total_hit_count() as i64);
        dict.set(
            "queued_props",
            st.time_stop_queue.prop_target_count() as i64,
        );
        dict.set("queued_npcs", st.time_stop_queue.npc_target_count() as i64);
        dict.set(
            "active_splatiens",
            st.ability_vfx.active_splatien_count() as i64,
        );
        dict.set("live_bananas", st.ability_vfx.live_banana_count() as i64);
        dict
    }

    /// Snapshot live Pack 2 wearable gizmo pools and active states for headless verification.
    #[func]
    fn debug_pack2_gizmo_state(&self) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let Some(st) = &self.state else {
            return dict;
        };
        let p2 = &st.ability_vfx.pack2;
        dict.set(
            "ferretzilla_scale",
            st.ferret.ability_state.ferretzilla_scale() as f64,
        );
        dict.set("mime_walls_live", p2.mime_walls_live() as i64);
        dict.set("tectonic_pillars_live", p2.tectonic_pillars_live() as i64);
        dict.set("vending_live", p2.vending_live() as i64);
        dict.set("bubbles_live", p2.bubbles_live() as i64);
        dict.set("bricks_live", p2.bricks_live() as i64);
        dict.set("portals_linked", p2.portals_linked());
        dict.set("mjolnir_out", p2.mjolnir_out());
        dict.set("psi_crane_held", p2.psi_crane_held() as i64);
        dict.set("katamari_stuck", p2.katamari_stuck() as i64);
        dict.set("checkout_tagged", p2.checkout_tagged() as i64);
        dict
    }

    /// Snapshot live Pack 3 wearable gizmo pools and active states for headless verification.
    #[func]
    fn debug_pack3_gizmo_state(&self) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let Some(st) = &self.state else {
            return dict;
        };
        let p3a = &st.ability_vfx.pack3a;
        let p3b = &st.ability_vfx.pack3b;
        dict.set(
            "ferret_visual_scale",
            st.ferret.ability_state.ferret_visual_scale() as f64,
        );
        dict.set("shadow_clones_live", p3a.shadow_clones_live() as i64);
        dict.set("rooster_chickens_live", p3a.rooster_chickens_live() as i64);
        dict.set("ufo_active", p3a.ufo_active());
        dict.set("meatballs_live", p3a.meatballs_live() as i64);
        dict.set("jump_pads_live", p3a.jump_pads_live() as i64);
        dict.set("pocket_void_held", p3a.pocket_void_held() as i64);
        dict.set("elastic_anchored", p3a.elastic_anchored());
        dict.set("tube_man_active", p3b.tube_man_active());
        dict.set("light_walls_live", p3b.light_walls_live() as i64);
        dict.set("cement_puddles_live", p3b.cement_puddles_live() as i64);
        dict.set("boomerang_active", p3b.boomerang_active());
        dict.set("winch_links_live", p3b.winch_links_live() as i64);
        dict.set("balloons_live", p3b.balloons_live() as i64);
        dict.set("pies_live", p3b.pies_live() as i64);
        dict
    }

    /// Snapshot live Pack 4 wearable gizmo pools and active states for headless verification.
    #[func]
    fn debug_pack4_gizmo_state(&self) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let Some(st) = &self.state else {
            return dict;
        };
        let p4a = &st.ability_vfx.pack4a;
        let p4b = &st.ability_vfx.pack4b;
        dict.set("pinball_bumpers_live", p4a.pinball_bumpers_live() as i64);
        dict.set("stormcloud_active", p4a.stormcloud_active());
        dict.set("dominoes_live", p4a.dominoes_live() as i64);
        dict.set("juggler_held", p4a.juggler_held() as i64);
        dict.set("cuckoo_active", p4a.cuckoo_active());
        dict.set("orbital_active", p4a.orbital_active());
        dict.set("saturn_held", p4a.saturn_held() as i64);
        dict.set("torpedo_active", p4a.torpedo_active());
        dict.set("welded_count", p4a.welded_count() as i64);
        dict.set("foam_hills_live", p4a.foam_hills_live() as i64);
        dict.set("seesaws_live", p4a.seesaws_live() as i64);
        dict.set("conveyors_live", p4a.conveyors_live() as i64);
        dict.set("zipline_linked", p4a.zipline_linked());
        dict.set("sentries_live", p4b.sentries_live() as i64);
        dict.set("ramps_live", p4b.ramps_live() as i64);
        dict.set("bouncy_castle_live", p4b.bouncy_castle_live() as i64);
        dict.set("hot_potato_active", p4b.hot_potato_active());
        dict.set("ice_tiles_live", p4b.ice_tiles_live() as i64);
        dict.set("quicksand_active", p4b.quicksand_active());
        dict.set("velcro_stacked", p4b.velcro_stacked() as i64);
        dict.set("coaster_loop_active", p4b.coaster_loop_active());
        dict.set("flippers_live", p4b.flippers_live() as i64);
        dict.set("bubble_elevator_active", p4b.bubble_elevator_active());
        dict.set("fishing_active", p4b.fishing_active());
        dict.set("wrecking_ball_active", p4b.wrecking_ball_active());
        dict.set("cheese_wheel_active", p4b.cheese_wheel_active());
        dict.set("boxing_traps_live", p4b.boxing_traps_live() as i64);
        dict.set("party_drone_active", p4b.party_drone_active());
        dict.set("paint_strips_live", p4b.paint_strips_live() as i64);
        dict.set("snowglobe_active", p4b.snowglobe_active());
        dict
    }

    /// Immediate callback wired to `Input::joy_connection_changed` for instant Bluetooth/USB
    /// controller connect/disconnect switching on Android, iOS, and desktop.
    #[func]
    fn _on_joy_connection_changed(&mut self, device_id: i64, connected: bool) {
        let Some(st) = &mut self.state else {
            return;
        };
        let Ok(dev_i32) = i32::try_from(device_id) else {
            return;
        };
        st.input.on_joy_connection_changed(dev_i32, connected);
        Self::drain_input_notices(st);
        Self::sync_touch_overlay(st);
    }

    /// Return live input modality, controller family, preset, modal visibility, camera pose, and badges.
    #[func]
    fn debug_input_state(&self) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let Some(st) = &self.state else {
            return dict;
        };
        let device_str = match st.input.active_device() {
            InputDeviceKind::KeyboardMouse => "KeyboardMouse",
            InputDeviceKind::Gamepad => "Gamepad",
            InputDeviceKind::Touch => "Touch",
        };
        let family_str = match st.input.resolved_family() {
            ControllerFamily::Xbox => "Xbox",
            ControllerFamily::PlayStation => "PlayStation",
            ControllerFamily::Nintendo => "Nintendo",
            ControllerFamily::Generic => "Generic",
        };
        let dev = st.input.active_device();
        let fam = st.input.resolved_family();
        let caps = st.input.platform_caps();
        dict.set("active_device", device_str);
        dict.set("controller_name", st.input.connected_controller_name());
        dict.set("controller_family", family_str);
        dict.set("has_controller", st.input.has_connected_controller());
        dict.set(
            "connected_controller_count",
            st.input.connected_controller_count() as i64,
        );
        dict.set("is_mobile_os", caps.is_mobile_os);
        dict.set("has_touchscreen", caps.has_touchscreen);
        dict.set("touch_controls_mode", st.input.touch_controls_mode().id());
        dict.set(
            "should_show_touch_controls",
            st.input.should_show_touch_controls(),
        );
        dict.set("touch_overlay_visible", st.touch_controls.is_visible());
        dict.set(
            "desktop_bottom_hud_visible",
            st.hud.is_desktop_bottom_hud_visible(),
        );
        dict.set("preset", st.input.profile.active_preset.id());
        dict.set("southpaw_sticks", st.input.profile.settings.southpaw_sticks);
        dict.set("move_stick_label", st.input.move_stick_label());
        dict.set("look_stick_label", st.input.look_stick_label());
        dict.set("controls_menu_visible", st.controls_menu.is_visible());
        dict.set("map_visible", st.hud.map_visible);
        dict.set("journal_visible", st.activity_journal.is_visible());
        dict.set("wardrobe_visible", st.wardrobe.is_visible());
        dict.set("is_capturing", st.input.is_capturing());
        dict.set("display_revision", st.input.display_revision() as i64);
        dict.set("camera_yaw", st.camera.yaw as f64);
        dict.set("camera_pitch", st.camera.pitch as f64);
        dict.set("camera_distance", st.camera.distance as f64);
        dict.set("selected_landmark", st.hud.selected_landmark().slug());
        dict.set("controls_hint_text", st.hud.controls_hint_text());
        dict.set("map_hint_text", st.hud.map_hint_text());
        dict.set("prompt_text", st.hud.prompt_text());
        dict.set(
            "toast_title",
            st.chaos.toast.as_ref().map_or("", |t| t.title.as_str()),
        );
        dict.set(
            "toast_subtitle",
            st.chaos.toast.as_ref().map_or("", |t| t.subtitle.as_str()),
        );
        dict.set(
            "interact_badge",
            st.input
                .profile
                .action_label(GameAction::Interact, dev, fam),
        );
        dict.set(
            "jump_badge",
            st.input.profile.action_label(GameAction::Jump, dev, fam),
        );
        dict.set(
            "ragdoll_badge",
            st.input.profile.action_label(GameAction::Ragdoll, dev, fam),
        );
        dict.set(
            "attack_badge",
            st.input.profile.action_label(GameAction::Attack, dev, fam),
        );
        dict.set(
            "ability_badge",
            st.input
                .profile
                .action_label(GameAction::WearableAbility, dev, fam),
        );
        dict.set(
            "pause_menu_badge",
            st.input
                .profile
                .action_label(GameAction::PauseMenu, dev, fam),
        );
        dict.set(
            "respawn_badge",
            st.input.profile.action_label(GameAction::Respawn, dev, fam),
        );
        dict.set(
            "cancel_event_badge",
            st.input
                .profile
                .action_label(GameAction::CancelEvent, dev, fam),
        );
        dict
    }

    /// Headless/debug hook: simulate mobile Android/iOS OS and touchscreen capabilities.
    #[func]
    fn debug_set_mobile_platform(
        &mut self,
        is_mobile_os: bool,
        has_touchscreen: bool,
    ) -> VarDictionary {
        if let Some(st) = &mut self.state {
            st.input
                .debug_set_platform_caps(is_mobile_os, has_touchscreen);
            Self::drain_input_notices(st);
            Self::sync_touch_overlay(st);
            st.hud.mark_dirty();
        }
        self.debug_input_state()
    }

    /// Headless/debug hook: simulate Bluetooth/USB controller connect or disconnect.
    #[func]
    fn debug_simulate_controller_connection(
        &mut self,
        device_id: i32,
        connected: bool,
        name: GString,
    ) -> VarDictionary {
        if let Some(st) = &mut self.state {
            st.input
                .debug_simulate_controller_connection(device_id, connected, &name.to_string());
            Self::drain_input_notices(st);
            Self::sync_touch_overlay(st);
            st.hud.mark_dirty();
        }
        self.debug_input_state()
    }

    /// Headless/debug hook: clear all simulated controllers and restore default platform policy.
    #[func]
    fn debug_clear_simulated_controllers(&mut self) {
        if let Some(st) = &mut self.state {
            st.input.debug_clear_simulated_controllers();
            Self::drain_input_notices(st);
            Self::sync_touch_overlay(st);
            st.hud.mark_dirty();
        }
    }

    /// Headless/debug hook: set `TouchControlsMode` (`"auto"`, `"always_on"`, `"off"`) and persist.
    #[func]
    fn debug_set_touch_controls_mode(&mut self, mode_id: GString) -> bool {
        let Some(mode) = TouchControlsMode::from_id(&mode_id.to_string()) else {
            return false;
        };
        let Some(st) = &mut self.state else {
            return false;
        };
        st.input.set_touch_controls_mode(mode);
        if let Err(err) = st.input.save_config() {
            godot_error!("controls_config save failed: {err}");
        }
        Self::sync_touch_overlay(st);
        st.hud.mark_dirty();
        true
    }

    /// Headless/debug hook: override controller button glyph style (`auto`, `xbox`, `playstation`, `nintendo`).
    #[func]
    fn debug_set_glyph_style(&mut self, style_id: GString) -> bool {
        let Some(style) = ControllerGlyphStyle::from_id(&style_id.to_string()) else {
            return false;
        };
        let Some(st) = &mut self.state else {
            return false;
        };
        st.input.profile.settings.glyph_style = style;
        st.input.profile.bump_revision();
        st.hud.mark_dirty();
        true
    }

    /// Headless/debug hook: inspect live mobile touch controls visibility, stick vector, and button centers.
    #[func]
    fn debug_touch_controls_state(&self) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let Some(st) = &self.state else {
            return dict;
        };
        let snap = st.touch_controls.debug_snapshot();
        dict.set("visible", snap.visible);
        dict.set("active_touch_count", snap.active_touch_count as i64);
        dict.set("stick_active", snap.stick_active);
        dict.set("stick_x", f64::from(snap.stick_x));
        dict.set("stick_z", f64::from(snap.stick_z));
        dict.set("sprint_active", snap.sprint_active);
        dict.set("sprint_locked", snap.sprint_locked);
        dict.set("held_buttons_mask", i64::from(snap.held_buttons_mask));
        dict.set("visible_buttons_mask", i64::from(snap.visible_buttons_mask));
        dict.set("stick_rest_center", st.touch_controls.stick_rest_center());
        dict.set("look_zone_center", st.touch_controls.look_zone_center());
        let mut centers = VarDictionary::new();
        for action in [
            GameAction::Jump,
            GameAction::Interact,
            GameAction::Attack,
            GameAction::WearableAbility,
            GameAction::Crouch,
            GameAction::Ragdoll,
            GameAction::Dook,
            GameAction::Sprint,
            GameAction::CycleAbility,
            GameAction::DetonateSplatiens,
            GameAction::CancelEvent,
            GameAction::PauseMenu,
            GameAction::ToggleMap,
            GameAction::ToggleWardrobe,
            GameAction::ToggleJournal,
            GameAction::CameraZoomCycle,
            GameAction::Respawn,
        ] {
            if let Some(pos) = st.touch_controls.button_center(action) {
                centers.set(action.id(), pos);
            }
        }
        dict.set("button_centers", &centers);
        dict
    }

    /// Headless/debug hook: inject a synthetic `InputEventScreenTouch` through the canonical pipeline.
    #[func]
    fn debug_inject_screen_touch(
        &mut self,
        finger_index: i32,
        x: f32,
        y: f32,
        pressed: bool,
    ) -> bool {
        let host = self.to_gd().upcast::<Node3D>();
        let vp_size = host
            .get_viewport()
            .map(|vp| vp.get_visible_rect().size)
            .filter(|sz| sz.x > 1.0 && sz.y > 1.0)
            .unwrap_or(Vector2::new(1280.0, 720.0));
        let Some(st) = &mut self.state else {
            return false;
        };
        let mut ev = InputEventScreenTouch::new_gd();
        ev.set_index(finger_index);
        ev.set_position(Vector2::new(x, y));
        ev.set_pressed(pressed);
        let base_ev = ev.upcast::<InputEvent>();
        let _ = st.input.handle_event(&base_ev);
        if Self::is_modal_open(st) || !st.touch_controls.is_visible() {
            return false;
        }
        st.touch_controls.handle_input_event(&base_ev, vp_size)
    }

    /// Headless/debug hook: inject a synthetic `InputEventScreenDrag` through the canonical pipeline.
    #[func]
    fn debug_inject_screen_drag(
        &mut self,
        finger_index: i32,
        x: f32,
        y: f32,
        rel_x: f32,
        rel_y: f32,
    ) -> bool {
        let host = self.to_gd().upcast::<Node3D>();
        let vp_size = host
            .get_viewport()
            .map(|vp| vp.get_visible_rect().size)
            .filter(|sz| sz.x > 1.0 && sz.y > 1.0)
            .unwrap_or(Vector2::new(1280.0, 720.0));
        let Some(st) = &mut self.state else {
            return false;
        };
        let mut ev = InputEventScreenDrag::new_gd();
        ev.set_index(finger_index);
        ev.set_position(Vector2::new(x, y));
        ev.set_relative(Vector2::new(rel_x, rel_y));
        let base_ev = ev.upcast::<InputEvent>();
        let _ = st.input.handle_event(&base_ev);
        if Self::is_modal_open(st) || !st.touch_controls.is_visible() {
            return false;
        }
        st.touch_controls.handle_input_event(&base_ev, vp_size)
    }

    /// Rebind an action's gamepad input using smart-swap conflict resolution and persist config.
    #[func]
    fn debug_rebind_gamepad_action(
        &mut self,
        action_id: GString,
        binding_str: GString,
    ) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let Some(st) = &mut self.state else {
            dict.set("ok", false);
            return dict;
        };
        let Some(action) = GameAction::from_id(&action_id.to_string()) else {
            dict.set("ok", false);
            return dict;
        };
        let Some(binding) = parse_debug_gamepad_binding(&binding_str.to_string()) else {
            dict.set("ok", false);
            return dict;
        };
        let res = st.input.profile.rebind_gamepad(action, binding);
        let save_ok = st.input.save_config().is_ok();
        st.hud.mark_dirty();
        let fam = st.input.resolved_family();
        dict.set("ok", true);
        dict.set("saved", save_ok);
        dict.set("action", res.action.id());
        dict.set("swapped_with", res.swapped_with.map_or("", GameAction::id));
        dict.set(
            "action_gamepad_label",
            st.input.profile.binding_label_gamepad(action, fam),
        );
        dict.set(
            "jump_gamepad_label",
            st.input
                .profile
                .binding_label_gamepad(GameAction::Jump, fam),
        );
        dict.set(
            "interact_gamepad_label",
            st.input
                .profile
                .binding_label_gamepad(GameAction::Interact, fam),
        );
        dict
    }

    /// Apply a named controller preset (`default`, `goat_sim`, `bumper_jumper`, `southpaw`).
    #[func]
    fn debug_apply_controller_preset(&mut self, preset_id: GString) -> bool {
        let Some(st) = &mut self.state else {
            return false;
        };
        let Some(preset) = ControllerPreset::from_id(&preset_id.to_string()) else {
            return false;
        };
        st.input.profile.apply_preset(preset);
        if let Err(err) = st.input.save_config() {
            godot_error!("controls_config save failed: {err}");
        }
        st.hud.mark_dirty();
        true
    }

    /// Reload `user://controls_config.cfg` from disk and return warning count plus preset.
    #[func]
    fn debug_reload_controls(&mut self) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let Some(st) = &mut self.state else {
            dict.set("ok", false);
            return dict;
        };
        let warnings = st.input.reload_config();
        st.hud.mark_dirty();
        let fam = st.input.resolved_family();
        dict.set("ok", true);
        dict.set("warning_count", warnings.len() as i64);
        dict.set("preset", st.input.profile.active_preset.id());
        dict.set(
            "interact_gamepad_label",
            st.input
                .profile
                .binding_label_gamepad(GameAction::Interact, fam),
        );
        dict.set(
            "jump_gamepad_label",
            st.input
                .profile
                .binding_label_gamepad(GameAction::Jump, fam),
        );
        dict
    }

    /// Reset all bindings and settings to canonical defaults and persist to disk.
    #[func]
    fn debug_reset_controls(&mut self) {
        let Some(st) = &mut self.state else {
            return;
        };
        st.input.profile.reset_all();
        if let Err(err) = st.input.save_config() {
            godot_error!("controls_config save failed: {err}");
        }
        st.hud.mark_dirty();
    }

    /// Snapshot Main Menu, Escape Menu, Save/Load, Settings, pause, and quit-intercept state.
    #[func]
    fn debug_menu_state(&self) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let Some(st) = &self.state else {
            return dict;
        };
        let screen = st.menus.screen();
        let mut occupied = Array::<bool>::new();
        for summary in &st.save_summaries {
            occupied.push(summary.occupied);
        }
        dict.set("screen", screen.id());
        dict.set("main_menu_visible", screen == crate::game::GameMenuScreen::MainMenu);
        dict.set(
            "escape_menu_visible",
            screen == crate::game::GameMenuScreen::EscapeMenu,
        );
        dict.set(
            "save_load_visible",
            matches!(screen, crate::game::GameMenuScreen::SaveLoad { .. }),
        );
        dict.set(
            "settings_visible",
            matches!(screen, crate::game::GameMenuScreen::Settings { .. }),
        );
        dict.set(
            "multiplayer_visible",
            matches!(screen, crate::game::GameMenuScreen::Multiplayer { .. }),
        );
        dict.set("controls_menu_visible", st.controls_menu.is_visible());
        dict.set("physics_paused", st.physics_paused);
        dict.set("hud_visible", st.hud.is_gameplay_hud_visible());
        dict.set("quit_requested", st.debug_quit_requested);
        dict.set("slot_occupied", &occupied);
        dict.set("chaos_score", st.chaos.total_score as i64);
        dict.set("play_time_secs", st.play_time_secs);
        dict.set("master_volume", f64::from(st.settings.master_volume));
        dict.set("sfx_volume", f64::from(st.settings.sfx_volume));
        dict.set("music_volume", f64::from(st.settings.music_volume));
        dict.set("pa_volume", f64::from(st.settings.pa_volume));
        dict.set("mute_all", st.settings.mute_all);
        dict.set("window_mode", st.settings.window_mode.id());
        dict.set("vsync_enabled", st.settings.vsync_enabled);
        dict.set("graphics_quality", st.settings.graphics_quality.id());
        dict.set("ui_scale", f64::from(st.settings.ui_scale));
        dict.set("base_fov_deg", f64::from(st.settings.base_fov_deg));
        dict.set("screen_shake_enabled", st.settings.screen_shake_enabled);
        dict.set("skip_cinematics", st.settings.skip_cinematics);
        dict
    }

    /// Host a multiplayer session on `port` (`<= 0` uses [`DEFAULT_MP_PORT`]) for E2E verification.
    #[func]
    fn debug_mp_host(&mut self, port: i32, player_name: GString) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let Some(st) = &mut self.state else {
            dict.set("ok", false);
            dict.set("error", "GameState not initialized");
            return dict;
        };
        let target_port = if port > 0 && port <= u16::MAX as i32 {
            port as u16
        } else {
            DEFAULT_MP_PORT
        };
        let name = player_name.to_string();
        let color = st.mp_prefs.color_idx;
        match Self::mp_start_host(st, target_port, MAX_PLAYERS as u8, &name, color) {
            Ok(bound_port) => {
                dict.set("ok", true);
                dict.set("port", i64::from(bound_port));
                dict.set("join_code", st.multiplayer.join_code());
                dict.set("error", "");
            }
            Err(err) => {
                dict.set("ok", false);
                dict.set("port", 0i64);
                dict.set("join_code", "");
                dict.set("error", err);
            }
        }
        dict
    }

    /// Join a multiplayer session by join code or `host:port` target for E2E verification.
    #[func]
    fn debug_mp_join(&mut self, target: GString, player_name: GString) -> bool {
        let Some(st) = &mut self.state else {
            return false;
        };
        let target_str = target.to_string();
        let name = player_name.to_string();
        let color = st.mp_prefs.color_idx;
        Self::mp_start_join(st, &target_str, &name, color).is_ok()
    }

    /// Disconnect from the active multiplayer session and despawn remote rigs.
    #[func]
    fn debug_mp_disconnect(&mut self) {
        if let Some(st) = &mut self.state {
            Self::mp_disconnect(st);
        }
    }

    /// Return live multiplayer role, roster, remote rigs, positions, and gear state.
    #[func]
    fn debug_mp_state(&self) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let Some(st) = &self.state else {
            return dict;
        };
        let snap = st.multiplayer.build_ui_snapshot();
        dict.set("role", Self::mp_role_label(snap.role));
        dict.set("is_active", st.multiplayer.is_active());
        dict.set("local_id", i64::from(snap.local_id));
        dict.set("bound_port", i64::from(snap.bound_port.unwrap_or(0)));
        dict.set("join_code", snap.join_code);
        dict.set("peer_count", st.multiplayer.peer_count() as i64);
        dict.set("remote_rig_count", st.remote_ferrets.rig_count() as i64);
        dict.set("ping_ms", i64::from(snap.ping_ms));
        dict.set("chaos_score", st.chaos.total_score as i64);
        dict.set("status_text", snap.status_text);
        dict.set("last_error", snap.last_error);
        dict.set("game_version", snap.game_version);
        dict.set("protocol_version", i64::from(snap.protocol_version));
        dict.set("content_compat_hash", i64::from(snap.content_compat_hash));
        dict.set("local_platform", snap.local_platform);

        let mut peer_names = Array::<GString>::new();
        let mut peer_ids = Array::<i32>::new();
        let mut peer_platforms = Array::<GString>::new();
        for row in &snap.roster {
            peer_names.push(&GString::from(&row.name));
            peer_ids.push(i32::from(row.id));
            peer_platforms.push(&GString::from(&row.platform_tag));
        }
        let mut peer_positions = Array::<Vector3>::new();
        let mut peer_gear = Array::<PackedInt32Array>::new();
        for sample in &st.mp_samples_scratch {
            peer_positions.push(Vector3::new(
                sample.pos_m[0],
                sample.pos_m[1],
                sample.pos_m[2],
            ));
            let mut gear_arr = PackedInt32Array::new();
            for &g in &sample.equipped_gear {
                gear_arr.push(if g == EMPTY_GEAR_SLOT {
                    -1
                } else {
                    i32::from(g)
                });
            }
            peer_gear.push(&gear_arr);
        }
        dict.set("peer_names", &peer_names);
        dict.set("peer_ids", &peer_ids);
        dict.set("peer_platforms", &peer_platforms);
        dict.set("peer_positions", &peer_positions);
        dict.set("peer_gear", &peer_gear);
        dict
    }

    /// Warp the local ferret safely beside connected peer `peer_id`.
    #[func]
    fn debug_mp_warp_to_peer(&mut self, peer_id: i32) -> bool {
        let Some(st) = &mut self.state else {
            return false;
        };
        let Ok(id) = u16::try_from(peer_id) else {
            return false;
        };
        Self::mp_warp_to_peer(st, id)
    }

    /// Trigger a local dook (and broadcast `GameplayNetEvent::Dook` when multiplayer is active).
    #[func]
    fn debug_mp_trigger_dook(&mut self) {
        if let Some(st) = &mut self.state {
            Self::trigger_dook(st);
        }
    }

    /// Award chaos points locally (automatically replicated to peers on the next physics tick).
    #[func]
    fn debug_mp_award_chaos(&mut self, points: i32, label: GString) {
        let Some(st) = &mut self.state else {
            return;
        };
        if points <= 0 {
            return;
        }
        let lbl = label.to_string();
        let text = if lbl.trim().is_empty() {
            "CHAOS"
        } else {
            lbl.as_str()
        };
        st.chaos
            .award_stunt(text, points as u32, Some(st.nearest_landmark));
    }

    /// Open the Main Menu overlay and pause gameplay physics.
    #[func]
    fn debug_open_main_menu(&mut self) {
        if let Some(st) = &mut self.state {
            Self::open_main_menu(st);
        }
    }

    /// Open the Escape Menu overlay and pause gameplay physics.
    #[func]
    fn debug_open_escape_menu(&mut self) {
        if let Some(st) = &mut self.state {
            Self::open_escape_menu(st);
        }
    }

    /// Intercept Quit requests in automated tests so Quit can be verified without exiting early.
    #[func]
    fn debug_set_intercept_quit(&mut self, intercept: bool) {
        if let Some(st) = &mut self.state {
            st.debug_intercept_quit = intercept;
            if intercept {
                st.debug_quit_requested = false;
            }
        }
    }

    /// Save the live game snapshot directly into `slot_id` (`autosave`, `slot_1`..`slot_3`).
    #[func]
    fn debug_save_slot(&mut self, slot_id: GString) -> bool {
        let Some(slot) = SaveSlotId::from_id(&slot_id.to_string()) else {
            return false;
        };
        let Some(st) = &mut self.state else {
            return false;
        };
        match Self::perform_save_to_slot(st, slot) {
            Ok(()) => true,
            Err(err) => {
                godot_error!("debug_save_slot failed: {err}");
                false
            }
        }
    }

    /// Load a saved game snapshot directly from `slot_id` (`autosave`, `slot_1`..`slot_3`).
    #[func]
    fn debug_load_slot(&mut self, slot_id: GString) -> bool {
        let Some(slot) = SaveSlotId::from_id(&slot_id.to_string()) else {
            return false;
        };
        let Some(st) = &mut self.state else {
            return false;
        };
        match Self::perform_load_from_slot(st, slot) {
            Ok(()) => true,
            Err(err) => {
                godot_error!("debug_load_slot failed: {err}");
                false
            }
        }
    }

    /// Delete a saved game slot from disk (`autosave`, `slot_1`..`slot_3`).
    #[func]
    fn debug_delete_slot(&mut self, slot_id: GString) -> bool {
        let Some(slot) = SaveSlotId::from_id(&slot_id.to_string()) else {
            return false;
        };
        let Some(st) = &mut self.state else {
            return false;
        };
        match delete_slot_in_user_dir(slot) {
            Ok(_) => {
                st.save_summaries = list_save_slot_summaries();
                true
            }
            Err(err) => {
                godot_error!("debug_delete_slot failed: {err}");
                false
            }
        }
    }

    /// Apply and persist partial global settings overrides from a GDScript `Dictionary`.
    #[func]
    fn debug_apply_game_settings(&mut self, dict: VarDictionary) -> bool {
        let Some(st) = &mut self.state else {
            return false;
        };
        if let Some(v) = dict.get("master_volume").and_then(|v| v.try_to::<f64>().ok()) {
            st.settings.master_volume = v as f32;
        }
        if let Some(v) = dict.get("sfx_volume").and_then(|v| v.try_to::<f64>().ok()) {
            st.settings.sfx_volume = v as f32;
        }
        if let Some(v) = dict.get("music_volume").and_then(|v| v.try_to::<f64>().ok()) {
            st.settings.music_volume = v as f32;
        }
        if let Some(v) = dict.get("pa_volume").and_then(|v| v.try_to::<f64>().ok()) {
            st.settings.pa_volume = v as f32;
        }
        if let Some(v) = dict.get("mute_all").and_then(|v| v.try_to::<bool>().ok()) {
            st.settings.mute_all = v;
        }
        if let Some(v) = dict.get("window_mode").and_then(|v| v.try_to::<GString>().ok())
            && let Some(mode) = WindowModeSetting::from_id(&v.to_string())
        {
            st.settings.window_mode = mode;
        }
        if let Some(v) = dict.get("vsync_enabled").and_then(|v| v.try_to::<bool>().ok()) {
            st.settings.vsync_enabled = v;
        }
        if let Some(v) = dict
            .get("graphics_quality")
            .and_then(|v| v.try_to::<GString>().ok())
            && let Some(q) = GraphicsQuality::from_id(&v.to_string())
        {
            st.settings.graphics_quality = q;
        }
        if let Some(v) = dict.get("ui_scale").and_then(|v| v.try_to::<f64>().ok()) {
            st.settings.ui_scale = v as f32;
        }
        if let Some(v) = dict.get("base_fov_deg").and_then(|v| v.try_to::<f64>().ok()) {
            st.settings.base_fov_deg = v as f32;
        }
        if let Some(v) = dict
            .get("screen_shake_enabled")
            .and_then(|v| v.try_to::<bool>().ok())
        {
            st.settings.screen_shake_enabled = v;
        }
        if let Some(v) = dict
            .get("skip_cinematics")
            .and_then(|v| v.try_to::<bool>().ok())
        {
            st.settings.skip_cinematics = v;
        }
        Self::apply_game_settings_live(st, true);
        true
    }

    /// Reload `user://game_settings.cfg` from disk and return warning count plus active settings.
    #[func]
    fn debug_reload_game_settings(&mut self) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let Some(st) = &mut self.state else {
            dict.set("ok", false);
            return dict;
        };
        let (loaded, warnings) = load_game_settings_from_user_dir();
        st.settings = loaded;
        Self::apply_game_settings_live(st, false);
        dict.set("ok", true);
        dict.set("warning_count", warnings.len() as i64);
        dict.set("master_volume", f64::from(st.settings.master_volume));
        dict.set("sfx_volume", f64::from(st.settings.sfx_volume));
        dict.set("music_volume", f64::from(st.settings.music_volume));
        dict.set("pa_volume", f64::from(st.settings.pa_volume));
        dict.set("mute_all", st.settings.mute_all);
        dict.set("window_mode", st.settings.window_mode.id());
        dict.set("vsync_enabled", st.settings.vsync_enabled);
        dict.set("graphics_quality", st.settings.graphics_quality.id());
        dict.set("ui_scale", f64::from(st.settings.ui_scale));
        dict.set("base_fov_deg", f64::from(st.settings.base_fov_deg));
        dict.set("screen_shake_enabled", st.settings.screen_shake_enabled);
        dict.set("skip_cinematics", st.settings.skip_cinematics);
        dict
    }

    /// Reset global game settings to canonical defaults and persist to `user://game_settings.cfg`.
    #[func]
    fn debug_reset_game_settings(&mut self) -> bool {
        let Some(st) = &mut self.state else {
            return false;
        };
        st.settings = GameSettings::default();
        Self::apply_game_settings_live(st, true);
        true
    }

    /// Snapshot story progression, mood array, and active `story_config.cfg` gates.
    #[func]
    fn debug_story_state(&self) -> VarDictionary {
        let Some(st) = &self.state else {
            return VarDictionary::new();
        };
        st.story.debug_story_state()
    }

    /// Jump deterministically to a canonical story stage ID and persist `user://story_save.cfg`.
    #[func]
    fn debug_set_story_stage(&mut self, stage: GString) -> bool {
        let Some(st) = &mut self.state else {
            return false;
        };
        let applied = st.story.debug_set_story_stage(&stage.to_string());
        if applied {
            Self::resync_story_world_state(st);
        }
        applied
    }

    /// Emit a canonical story trigger ID once (idempotent `u128` dedup) and persist on change.
    #[func]
    fn debug_emit_story_trigger(&mut self, trigger_id: GString) -> bool {
        let Some(st) = &mut self.state else {
            return false;
        };
        let fired = st.story.debug_emit_story_trigger(&trigger_id.to_string());
        if fired {
            let fpos = st.ferret.pos();
            Self::process_story_events(st, [fpos.x, fpos.y, fpos.z], Self::is_automated_run(st));
            let story_moods = st.story.biome_moods();
            st.npcs.set_biome_moods(story_moods);
            st.story_overlay.apply_biome_moods(story_moods);
            Self::sync_story_shader_globals(st);
        }
        fired
    }

    /// Explicitly persist live story state to `user://story_save.cfg` for backed-up test scripts.
    #[func]
    fn debug_flush_story_save(&mut self) -> bool {
        let Some(st) = &mut self.state else {
            return false;
        };
        st.story.debug_flush_story_save()
    }

    /// Reload `user://story_save.cfg` from disk and return load status, warnings, and summary.
    #[func]
    fn debug_reload_story_save(&mut self) -> VarDictionary {
        let Some(st) = &mut self.state else {
            let mut dict = VarDictionary::new();
            dict.set("loaded", false);
            return dict;
        };
        let dict = st.story.debug_reload_story_save();
        Self::resync_story_world_state(st);
        dict
    }

    /// Reset story progression to `Onboarding` and delete `user://story_save.cfg`.
    #[func]
    fn debug_reset_story_save(&mut self) -> bool {
        let Some(st) = &mut self.state else {
            return false;
        };
        let ok = st.story.debug_reset_story_save();
        Self::resync_story_world_state(st);
        ok
    }

    /// Snapshot active PA loudspeaker line and queue counters.
    #[func]
    fn debug_pa_queue_state(&self) -> VarDictionary {
        let Some(st) = &self.state else {
            return VarDictionary::new();
        };
        st.story.debug_pa_queue_state()
    }

    /// Snapshot `StoryWorldOverlay` mount counts and active story shader globals.
    #[func]
    fn debug_story_overlay_state(&self) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let Some(st) = &self.state else {
            dict.set("mounted", false);
            return dict;
        };
        let stats = st.story_overlay.stats();
        dict.set("mounted", stats.mounted);
        dict.set("landmark_groups", stats.landmark_groups as i64);
        let mut madness = Array::<f64>::new();
        for value in st.last_biome_madness {
            madness.push(f64::from(value));
        }
        dict.set("g_biome_madness", &madness);
        dict.set("g_dome_frost", f64::from(st.last_dome_frost));
        dict.set("g_story_celebration", f64::from(st.last_story_celebration));
        dict.set("order_active_count", stats.order_active_count as i64);
        dict.set("madness_active_count", stats.madness_active_count as i64);
        dict.set("pa_loudspeakers", st.story_overlay.pa_loudspeaker_count() as i64);
        dict
    }

    /// Snapshot audio bus layout, Master LPF validity, 6-stem music weights, and PA state.
    #[func]
    fn debug_story_audio_state(&self) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let server = AudioServer::singleton();
        let bus_count = server.get_bus_count();
        let mut bus_names = Array::<GString>::new();
        for idx in 0..bus_count {
            bus_names.push(&server.get_bus_name(idx));
        }
        let sfx_bus_idx = if bus_count > 0 {
            i64::from(server.get_bus_index(SFX_BUS_NAME))
        } else {
            -1
        };
        let music_bus_idx = if bus_count > 0 {
            i64::from(server.get_bus_index(MUSIC_BUS_NAME))
        } else {
            -1
        };
        let pa_bus_idx = if bus_count > 0 {
            i64::from(server.get_bus_index(PA_BUS_NAME))
        } else {
            -1
        };
        dict.set("bus_names", &bus_names);
        dict.set("sfx_bus_idx", sfx_bus_idx);
        dict.set("music_bus_idx", music_bus_idx);
        dict.set("pa_bus_idx", pa_bus_idx);
        dict.set("underwater_lpf_valid", Self::has_master_low_pass_filter());

        let Some(st) = &self.state else {
            dict.set("music_stem_weights", &Array::<f64>::new());
            dict.set("pa_subtitle", "");
            dict.set("pa_speaker_count", 0_i64);
            dict.set("pa_active_line_id", 0_i64);
            return dict;
        };
        let mut weights = Array::<f64>::new();
        for w in st.music.weights() {
            weights.push(f64::from(w));
        }
        dict.set("music_stem_weights", &weights);
        dict.set("pa_subtitle", st.pa_system.active_subtitle());
        dict.set("pa_speaker_count", st.pa_system.speaker_count() as i64);
        let active_id = st
            .pa_system
            .active_line_id()
            .map_or(0_i64, |id| i64::from(id.number()));
        dict.set("pa_active_line_id", active_id);
        dict
    }

    /// Snapshot M2 `CameraDirector` / `OrbitCamera` cinematography state.
    #[func]
    fn debug_cinematography_state(&self) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let Some(st) = &self.state else {
            dict.set("mode", "");
            dict.set("story_time_scale", 1.0_f64);
            dict.set("hud_suppressed", false);
            dict.set("fov_deg", 0.0_f64);
            dict.set("fov_min_deg", 0.0_f64);
            dict.set("completed_beats", 0_i64);
            return dict;
        };
        dict.set("mode", st.camera.director_mode().id());
        dict.set(
            "story_time_scale",
            f64::from(st.camera.director_story_time_scale()),
        );
        dict.set("hud_suppressed", st.camera.director_suppress_hud());
        dict.set("fov_deg", f64::from(st.camera.fov_deg()));
        dict.set("fov_min_deg", f64::from(st.camera.fov_min_deg()));
        dict.set(
            "completed_beats",
            i64::from(st.camera.completed_beats_count()),
        );
        dict
    }

    /// Request a cinematography beat by canonical `CameraBeatKind` name.
    #[func]
    fn debug_request_camera_beat(&mut self, beat_id: GString, force_bypass: bool) -> bool {
        let Some(kind) = parse_camera_beat_kind(&beat_id.to_string()) else {
            return false;
        };
        let Some(st) = &mut self.state else {
            return false;
        };
        let fpos = st.ferret.pos();
        let bypass =
            force_bypass || Self::is_automated_run(st) || st.story.state().skip_cinematics;
        st.camera.request_beat(CameraBeatRequest {
            kind,
            focus_pos: [fpos.x, fpos.y, fpos.z],
            secondary_pos: None,
            yaw_rad: st.camera.yaw,
            bypass,
        })
    }

    /// Snapshot M2 story actor rigs (ferret nose socket/anim, stray dog, cleaning bot pool).
    #[func]
    fn debug_story_actors_state(&self) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let Some(st) = &self.state else {
            dict.set("ferret_has_nose_socket", false);
            dict.set("ferret_story_anim", "");
            dict.set("dog_mounted", false);
            dict.set("dog_state", "");
            dict.set("cleaning_bot_pool_cap", 0_i64);
            dict.set("cleaning_bot_active", 0_i64);
            return dict;
        };
        let anim_id = st
            .ferret
            .active_story_anim()
            .map_or("", |anim| anim.id());
        dict.set("ferret_has_nose_socket", st.ferret.has_nose_socket());
        dict.set("ferret_story_anim", anim_id);
        dict.set("dog_mounted", st.stray_dog.is_mounted());
        dict.set("dog_state", st.stray_dog.clip().id());
        dict.set(
            "cleaning_bot_pool_cap",
            st.cleaning_bots.pool_cap() as i64,
        );
        dict.set(
            "cleaning_bot_active",
            st.cleaning_bots.active_count() as i64,
        );
        dict
    }

    /// Trigger an expressive `FerretStoryAnim` clip by canonical ID (`false` if unknown).
    #[func]
    fn debug_trigger_ferret_story_anim(&mut self, anim_id: GString) -> bool {
        let Some(anim) = FerretStoryAnim::parse_id(&anim_id.to_string()) else {
            return false;
        };
        let Some(st) = &mut self.state else {
            return false;
        };
        st.ferret.trigger_story_anim(anim);
        true
    }

    /// Snapshot M3 Episode 1 vertical-slice state (`MainHoardDen`, overlays, dog gate, shinies).
    #[func]
    fn debug_ep1_state(&self) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let Some(st) = &self.state else {
            dict.set("main_den_mounted", false);
            dict.set("main_den_stage", 0_i64);
            dict.set("stage_1_visible", false);
            dict.set("ep1_order_props", 0_i64);
            dict.set("ep1_madness_props", 0_i64);
            dict.set("dog_gate_open", false);
            dict.set("dog_state", "");
            dict.set("ep1_completed", false);
            dict.set("rusty_ladle_collected", false);
            dict.set("rusty_ladle_deposited", false);
            dict.set("ep1_secret_nods", 0_i64);
            return dict;
        };
        let state = st.story.state();
        dict.set("main_den_mounted", st.main_hoard_den.is_mounted());
        dict.set("main_den_stage", i64::from(st.main_hoard_den.stage()));
        dict.set("stage_1_visible", st.main_hoard_den.is_stage_visible(1));
        dict.set(
            "ep1_order_props",
            st.story_overlay.ep1_order_prop_count() as i64,
        );
        dict.set(
            "ep1_madness_props",
            st.story_overlay.ep1_madness_prop_count() as i64,
        );
        dict.set("dog_gate_open", st.story_overlay.ep1_dog_gate_open());
        dict.set("dog_state", st.stray_dog.clip().id());
        dict.set(
            "ep1_completed",
            state.episodes_completed[EpisodeId::Ep1.index()],
        );
        dict.set(
            "rusty_ladle_collected",
            state.shinies_collected[ShinyKind::RustySoupLadle.index()],
        );
        dict.set(
            "rusty_ladle_deposited",
            state.shinies_deposited[ShinyKind::RustySoupLadle.index()],
        );
        dict.set("ep1_secret_nods", i64::from(st.story.ep1_secret_nods_count()));
        dict
    }

    /// Snapshot M4 Episode 2 Suburban/Rurban state (overlays, cloche, barricade, teacup, nods).
    #[func]
    fn debug_ep2_state(&self) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let Some(st) = &self.state else {
            dict.set("main_den_stage", 0_i64);
            dict.set("stage_2_visible", false);
            dict.set("ep2_order_props", 0_i64);
            dict.set("ep2_madness_props", 0_i64);
            dict.set("cloche_popped", false);
            dict.set("skate_barricade_open", false);
            dict.set("ep2_completed", false);
            dict.set("cracked_teacup_collected", false);
            dict.set("cracked_teacup_deposited", false);
            dict.set("ep2_secret_nods", 0_i64);
            return dict;
        };
        let state = st.story.state();
        dict.set("main_den_stage", i64::from(st.main_hoard_den.stage()));
        dict.set("stage_2_visible", st.main_hoard_den.is_stage_visible(2));
        dict.set(
            "ep2_order_props",
            st.story_overlay.ep2_order_prop_count() as i64,
        );
        dict.set(
            "ep2_madness_props",
            st.story_overlay.ep2_madness_prop_count() as i64,
        );
        dict.set("cloche_popped", st.story_overlay.ep2_cloche_popped());
        dict.set(
            "skate_barricade_open",
            st.story_overlay.ep2_skate_barricade_open(),
        );
        dict.set(
            "ep2_completed",
            state.episodes_completed[EpisodeId::Ep2.index()],
        );
        dict.set(
            "cracked_teacup_collected",
            state.shinies_collected[ShinyKind::CrackedTeacup.index()],
        );
        dict.set(
            "cracked_teacup_deposited",
            state.shinies_deposited[ShinyKind::CrackedTeacup.index()],
        );
        dict.set("ep2_secret_nods", i64::from(st.story.ep2_secret_nods_count()));
        dict
    }

    /// Snapshot M5 Episode 3 Urban/Museum state (overlays, vent, vault, photo, bots, nods).
    #[func]
    fn debug_ep3_state(&self) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let Some(st) = &self.state else {
            dict.set("main_den_stage", 0_i64);
            dict.set("stage_3_visible", false);
            dict.set("ep3_order_props", 0_i64);
            dict.set("ep3_madness_props", 0_i64);
            dict.set("vent_entered", false);
            dict.set("vault_open", false);
            dict.set("photo_taken", false);
            dict.set("ep3_completed", false);
            dict.set("old_photo_collected", false);
            dict.set("old_photo_deposited", false);
            dict.set("ep3_secret_nods", 0_i64);
            dict.set("lobby_bots_active", 0_i64);
            return dict;
        };
        let state = st.story.state();
        dict.set("main_den_stage", i64::from(st.main_hoard_den.stage()));
        dict.set("stage_3_visible", st.main_hoard_den.is_stage_visible(3));
        dict.set(
            "ep3_order_props",
            st.story_overlay.ep3_order_prop_count() as i64,
        );
        dict.set(
            "ep3_madness_props",
            st.story_overlay.ep3_madness_prop_count() as i64,
        );
        dict.set(
            "vent_entered",
            st.story.was_trigger_fired("T_EP3_VENT_ENTER"),
        );
        dict.set("vault_open", st.story_overlay.ep3_vault_open());
        dict.set("photo_taken", st.story_overlay.ep3_photo_taken());
        dict.set(
            "ep3_completed",
            state.episodes_completed[EpisodeId::Ep3.index()],
        );
        dict.set(
            "old_photo_collected",
            state.shinies_collected[ShinyKind::OldPhoto.index()],
        );
        dict.set(
            "old_photo_deposited",
            state.shinies_deposited[ShinyKind::OldPhoto.index()],
        );
        dict.set("ep3_secret_nods", i64::from(st.story.ep3_secret_nods_count()));
        let lobby_bots = if st.ep3_lobby_bots_active {
            st.cleaning_bots.active_count() as i64
        } else {
            0_i64
        };
        dict.set("lobby_bots_active", lobby_bots);
        dict
    }

    /// Snapshot M6 Episode 4 Megalopolis & Pre-Climax Den Reveal/Dome Lockdown state.
    #[func]
    fn debug_ep4_state(&self) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let Some(st) = &self.state else {
            dict.set("main_den_stage", 0_i64);
            dict.set("stage_4_visible", false);
            dict.set("ep4_order_props", 0_i64);
            dict.set("ep4_madness_props", 0_i64);
            dict.set("ep4_station_count", 0_i64);
            dict.set("turnstile_jammed", false);
            dict.set("rail_derailed", false);
            dict.set("rail_schedule_state", "on_time");
            dict.set("atrium_unlocked", false);
            dict.set("trophy_taken", false);
            dict.set("ep4_completed", false);
            dict.set("trophy_collected", false);
            dict.set("trophy_deposited", false);
            dict.set("dome_frosted_shutters", false);
            dict.set("g_dome_frost", 0.0_f64);
            dict.set("phase", "Onboarding");
            dict.set("ep4_secret_nods", 0_i64);
            return dict;
        };
        let state = st.story.state();
        let rail_state = st.vehicles.rail_schedule_state(RailLoopId::MegalopolisLoop);
        dict.set("main_den_stage", i64::from(st.main_hoard_den.stage()));
        dict.set("stage_4_visible", st.main_hoard_den.is_stage_visible(4));
        dict.set(
            "ep4_order_props",
            st.story_overlay.ep4_order_prop_count() as i64,
        );
        dict.set(
            "ep4_madness_props",
            st.story_overlay.ep4_madness_prop_count() as i64,
        );
        dict.set(
            "ep4_station_count",
            st.story_overlay.ep4_station_count() as i64,
        );
        dict.set("turnstile_jammed", st.story_overlay.ep4_turnstile_jammed());
        dict.set("rail_derailed", st.story.is_ep4_rail_derailed());
        dict.set("rail_schedule_state", rail_state.id());
        dict.set("atrium_unlocked", st.story_overlay.ep4_atrium_unlocked());
        dict.set("trophy_taken", st.story_overlay.ep4_trophy_taken());
        dict.set(
            "ep4_completed",
            state.episodes_completed[EpisodeId::Ep4.index()],
        );
        dict.set(
            "trophy_collected",
            state.shinies_collected[ShinyKind::GlowingKidsTrophy.index()],
        );
        dict.set(
            "trophy_deposited",
            state.shinies_deposited[ShinyKind::GlowingKidsTrophy.index()],
        );
        dict.set(
            "dome_frosted_shutters",
            st.story_overlay.dome_frosted_shutters_raised(),
        );
        dict.set("g_dome_frost", f64::from(st.last_dome_frost));
        dict.set("phase", state.phase.id());
        dict.set("ep4_secret_nods", i64::from(st.story.ep4_secret_nods_count()));
        dict
    }

    /// Snapshot M7 `ObservationDome` Climax Heist (Beats 1–8) & Post-Game Sandbox state.
    #[func]
    fn debug_climax_state(&self) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let Some(st) = &self.state else {
            dict.set("phase", "Onboarding");
            dict.set("dome_bots_active", 0_i64);
            dict.set("vent_dumped", false);
            dict.set("drawer_open", false);
            dict.set("sticker_attached", false);
            dict.set("console_shattered", false);
            dict.set("shard_pool_cap", 0_i64);
            dict.set("active_shard_count", 0_i64);
            dict.set("postgame_dressing", false);
            dict.set("unlock_wave_progress", 0.0_f64);
            dict.set("g_dome_frost", 0.0_f64);
            dict.set("g_story_celebration", 0.0_f64);
            dict.set("story_time_scale", 1.0_f64);
            dict.set("combined_world_time_scale", 1.0_f64);
            dict.set("all_biomes_celebration", false);
            dict.set("frosted_shutters", false);
            return dict;
        };
        let state = st.story.state();
        let story_ts = st.camera.director_story_time_scale();
        let combined_ts =
            combine_world_time_scales(st.ferret.ability_state.world_time_scale(), story_ts);
        let dome_bots = if st.dome_bots_active {
            st.cleaning_bots.active_count() as i64
        } else {
            0_i64
        };
        let all_celebration = state
            .biome_moods
            .iter()
            .all(|&m| m == crate::game::story::BiomeMood::Celebration);
        dict.set("phase", state.phase.id());
        dict.set("dome_bots_active", dome_bots);
        dict.set("vent_dumped", st.climax_dome.is_vent_dumped());
        dict.set("drawer_open", st.climax_dome.is_drawer_open());
        dict.set("sticker_attached", st.climax_dome.is_sticker_attached());
        dict.set("console_shattered", st.climax_dome.is_console_shattered());
        dict.set("shard_pool_cap", st.climax_dome.shard_pool_cap() as i64);
        dict.set(
            "active_shard_count",
            st.climax_dome.active_shard_count() as i64,
        );
        dict.set(
            "postgame_dressing",
            st.climax_dome.is_postgame_dressing_visible(),
        );
        dict.set(
            "unlock_wave_progress",
            f64::from(st.story.unlock_wave_progress()),
        );
        dict.set("g_dome_frost", f64::from(st.last_dome_frost));
        dict.set("g_story_celebration", f64::from(st.last_story_celebration));
        dict.set("story_time_scale", f64::from(story_ts));
        dict.set("combined_world_time_scale", f64::from(combined_ts));
        dict.set("all_biomes_celebration", all_celebration);
        dict.set(
            "frosted_shutters",
            st.story_overlay.dome_frosted_shutters_raised(),
        );
        dict
    }
}

#[inline]
fn lookout_ranger_act(ep1_completed: bool, clipboard_fired: bool) -> StoryActKind {
    if ep1_completed {
        StoryActKind::FetchToss
    } else if clipboard_fired {
        StoryActKind::ClipboardDrop
    } else {
        StoryActKind::FoghornPull
    }
}

#[inline]
fn hoa_president_act(ep2_completed: bool) -> StoryActKind {
    if ep2_completed {
        StoryActKind::SheepishGrin
    } else {
        StoryActKind::ProtractorSweat
    }
}

#[inline]
fn founder_act_for_phase(phase: StoryPhase) -> Option<StoryActKind> {
    match phase {
        StoryPhase::Climax(
            ClimaxBeat::Beat2 | ClimaxBeat::Beat3 | ClimaxBeat::Beat4 | ClimaxBeat::Beat5,
        ) => Some(StoryActKind::CardiganBackStep),
        StoryPhase::Climax(ClimaxBeat::Beat6 | ClimaxBeat::Beat7) => {
            Some(StoryActKind::ClipboardDropReveal)
        }
        StoryPhase::Climax(ClimaxBeat::Beat8) | StoryPhase::PostGameSandbox => {
            Some(StoryActKind::PostGameTrophySit)
        }
        _ => None,
    }
}

#[inline]
fn world_to_landmark_local(origin: Vector3, yaw: f32, pos: Vector3) -> [f32; 3] {
    let dx = pos.x - origin.x;
    let dy = pos.y - origin.y;
    let dz = pos.z - origin.z;
    let (s, c) = yaw.sin_cos();
    [dx * c - dz * s, dy, dx * s + dz * c]
}

#[inline]
fn world_to_museum_local(points: &Ep3MuseumPoints, pos: Vector3) -> [f32; 3] {
    world_to_landmark_local(points.origin, points.yaw, pos)
}

#[inline]
fn point_in_aabb(p: [f32; 3], min: [f32; 3], max: [f32; 3]) -> bool {
    p[0] >= min[0]
        && p[0] <= max[0]
        && p[1] >= min[1]
        && p[1] <= max[1]
        && p[2] >= min[2]
        && p[2] <= max[2]
}

fn parse_camera_beat_kind(raw: &str) -> Option<CameraBeatKind> {
    match raw.trim() {
        "SoftLookAtBias" => Some(CameraBeatKind::SoftLookAtBias),
        "BiomeBloomPostcard" => Some(CameraBeatKind::BiomeBloomPostcard),
        "DenDepositFraming" => Some(CameraBeatKind::DenDepositFraming),
        "DenTreehouseReveal" => Some(CameraBeatKind::DenTreehouseReveal),
        "ClimaxBulletTimeOrbit" => Some(CameraBeatKind::ClimaxBulletTimeOrbit),
        _ => None,
    }
}

fn parse_debug_gamepad_binding(raw: &str) -> Option<GamepadBinding> {
    if let Some(parsed) = GamepadBinding::parse(raw) {
        return Some(parsed);
    }
    match raw.trim() {
        "PadA" | "PadSouth" => Some(GamepadBinding::Button(PadButton::South)),
        "PadB" | "PadEast" => Some(GamepadBinding::Button(PadButton::East)),
        "PadX" | "PadWest" => Some(GamepadBinding::Button(PadButton::West)),
        "PadY" | "PadNorth" => Some(GamepadBinding::Button(PadButton::North)),
        "PadLB" => Some(GamepadBinding::Button(PadButton::LeftShoulder)),
        "PadRB" => Some(GamepadBinding::Button(PadButton::RightShoulder)),
        "PadL3" => Some(GamepadBinding::Button(PadButton::LeftStick)),
        "PadR3" => Some(GamepadBinding::Button(PadButton::RightStick)),
        "PadBack" => Some(GamepadBinding::Button(PadButton::Back)),
        "PadStart" => Some(GamepadBinding::Button(PadButton::Start)),
        _ => None,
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
        rs.global_shader_parameter_set(&names.ferret_pos, &Vector3::ZERO.to_variant());
        rs.global_shader_parameter_set(&names.underwater_factor, &0.0_f32.to_variant());
        Self::push_story_shader_globals(names, [0.0; EPISODE_COUNT], 0.0, 0.0);
    }

    fn push_story_shader_globals(
        names: &ShaderGlobalNames,
        madness: [f32; EPISODE_COUNT],
        dome_frost: f32,
        celebration: f32,
    ) {
        let mut rs = RenderingServer::singleton();
        rs.global_shader_parameter_set(
            &names.biome_madness,
            &Vector4::new(madness[0], madness[1], madness[2], madness[3]).to_variant(),
        );
        rs.global_shader_parameter_set(&names.dome_frost, &dome_frost.to_variant());
        rs.global_shader_parameter_set(&names.story_celebration, &celebration.to_variant());
    }

    fn sync_story_bots(st: &mut GameState, ferret_pos: Vector3) {
        let phase = st.story.state().phase;
        let dome_origin = st.climax_dome.world_points().dome_origin;
        let dome_dx = ferret_pos.x - dome_origin.x;
        let dome_dz = ferret_pos.z - dome_origin.z;
        let near_dome = dome_dx * dome_dx + dome_dz * dome_dz <= DOME_BOT_ACTIVATE_RADIUS_SQ_M;
        let dome_climax_active =
            matches!(phase, StoryPhase::Climax(b) if b >= ClimaxBeat::Beat2);
        let postgame = st.story.is_postgame_sandbox();
        let want_dome_bots = dome_climax_active || (postgame && near_dome);

        if want_dome_bots {
            if !st.dome_bots_active || st.ep3_lobby_bots_active {
                st.dome_bots_active = true;
                st.ep3_lobby_bots_active = false;
                st.cleaning_bots.configure_zone(
                    st.climax_dome.world_points().ring_center_pos,
                    CLIMAX_DOME_BOT_COUNT,
                    DOME_BOT_PATROL_RADIUS_M,
                );
            }
            st.cleaning_bots.set_postgame_party(postgame);
            return;
        }

        let ep3_completed = st.story.state().episodes_completed[EpisodeId::Ep3.index()];
        let dx = ferret_pos.x - st.ep3_museum_points.origin.x;
        let dz = ferret_pos.z - st.ep3_museum_points.origin.z;
        let near_museum = dx * dx + dz * dz <= MUSEUM_BOT_ACTIVATE_RADIUS_SQ_M;
        let vent_entered = st.story.was_trigger_fired("T_EP3_VENT_ENTER");
        let want_museum_bots = !ep3_completed && (near_museum || vent_entered);

        if want_museum_bots {
            if !st.ep3_lobby_bots_active || st.dome_bots_active {
                st.ep3_lobby_bots_active = true;
                st.dome_bots_active = false;
                st.cleaning_bots.set_postgame_party(false);
                st.cleaning_bots.configure_zone(
                    st.ep3_museum_points.lobby_bots_center,
                    MUSEUM_LOBBY_BOT_COUNT,
                    MUSEUM_LOBBY_BOT_RADIUS_M,
                );
            }
            return;
        }

        if st.ep3_lobby_bots_active || st.dome_bots_active {
            st.ep3_lobby_bots_active = false;
            st.dome_bots_active = false;
            st.cleaning_bots.set_postgame_party(false);
            st.cleaning_bots.configure_zone(Vector3::ZERO, 0, 0.0);
        }
    }

    fn record_grabbed_prop_story(st: &mut GameState, pidx: usize) {
        let Some(prop) = st.props.props.get(pidx) else {
            return;
        };
        let kind = prop.kind;
        if let Some(shiny) = story_shiny_from_prop_kind(kind) {
            st.story.on_item_grabbed(shiny);
        }
        let is_museum_decoy = matches!(
            kind,
            PropKind::CoffeeCup | PropKind::TrafficCone | PropKind::FloppyFish
        ) && prop.body.is_instance_valid()
            && prop.body.is_inside_tree()
            && {
                let local =
                    world_to_museum_local(&st.ep3_museum_points, prop.body.get_global_position());
                local[0].abs() <= MUSEUM_BOUNDS_HALF_X_M
                    && local[1] >= MUSEUM_BOUNDS_MIN_Y_M
                    && local[1] <= MUSEUM_BOUNDS_MAX_Y_M
                    && local[2] >= MUSEUM_BOUNDS_MIN_Z_M
                    && local[2] <= MUSEUM_BOUNDS_MAX_Z_M
            };
        if kind == PropKind::BlankWhiteCube || is_museum_decoy {
            st.story.on_cube_swapped();
            st.story_overlay
                .set_ep3_vault_open(st.story.is_ep3_vault_open());
        }
    }

    fn process_story_events(st: &mut GameState, fpos_arr: [f32; 3], is_auto: bool) {
        let bypass_cinematics = is_auto || st.story.state().skip_cinematics;
        let ep1_gate_open = st.story.is_ep1_dog_gate_open();
        let ep1_completed = st.story.state().episodes_completed[EpisodeId::Ep1.index()];
        if ep1_gate_open && !st.last_ep1_dog_gate_open {
            st.last_ep1_dog_gate_open = true;
            st.story_overlay.set_ep1_dog_gate_open(true);
            if !ep1_completed {
                st.stray_dog.set_clip(DogAnimClip::EchoChase);
                st.ability_vfx
                    .juice
                    .emit_foghorn_goose_puff(st.ep1_lookout_points.foghorn_pos, FOGHORN_PUFF_DIR);
                st.camera.add_shake(FOGHORN_SHAKE_AMOUNT);
                if !is_auto {
                    st.audio.play_story_chime(SfxKind::TubaHonk, 0.05, -4.0);
                }
            }
        }

        let mut need_sync_bots = false;
        let mut need_sync_ep3_vault = false;
        let mut need_sync_dome_frost = false;
        let mut need_sync_climax_dome = false;
        let mut force_raise_shutters = false;
        let mut shatter_handled = false;
        let mut postgame_handled = false;
        let mut ep1_done = ep1_completed;
        let mut should_autosave = false;
        for event in st.story.drain_events() {
            if is_autosave_milestone(&event) {
                should_autosave = true;
            }
            match event {
                StoryEvent::CameraBeatRequested(kind) => {
                    let (focus_pos, secondary_pos) = match kind {
                        CameraBeatKind::DenTreehouseReveal => {
                            let den_pos = st.main_hoard_den.world_pos();
                            let dome_pos = st.ep4_mega_points.dome_origin;
                            (
                                [den_pos.x, den_pos.y, den_pos.z],
                                Some([dome_pos.x, dome_pos.y, dome_pos.z]),
                            )
                        }
                        CameraBeatKind::ClimaxBulletTimeOrbit => {
                            let pts = st.climax_dome.world_points();
                            (
                                [pts.console_pos.x, pts.console_pos.y, pts.console_pos.z],
                                Some([pts.founder_pos.x, pts.founder_pos.y, pts.founder_pos.z]),
                            )
                        }
                        _ => (fpos_arr, None),
                    };
                    st.camera.request_beat(CameraBeatRequest {
                        kind,
                        focus_pos,
                        secondary_pos,
                        yaw_rad: st.camera.yaw,
                        bypass: bypass_cinematics,
                    });
                }
                StoryEvent::ShinyCollected(shiny) => match shiny {
                    ShinyKind::RustySoupLadle => {
                        st.ferret.trigger_story_anim(FerretStoryAnim::SniffSneeze);
                        if !is_auto {
                            st.audio.play_story_chime(SfxKind::HoardChime, 0.05, -4.0);
                        }
                    }
                    ShinyKind::CrackedTeacup => {
                        st.story_overlay.set_ep2_cloche_popped(true);
                        st.ability_vfx
                            .juice
                            .emit_cloche_pop(st.ep2_perfection_points.cloche_pos);
                        st.camera.add_fov_punch(CLOCHE_FOV_PUNCH_DEG);
                        if !is_auto {
                            st.audio.play_story_chime(SfxKind::PlungerPop, 0.08, -3.5);
                        }
                    }
                    ShinyKind::OldPhoto => {
                        st.story_overlay.set_ep3_photo_taken(true);
                        st.ferret.trigger_story_anim(FerretStoryAnim::SniffSneeze);
                        if !is_auto {
                            st.audio.play_story_chime(SfxKind::HoardChime, 0.05, -4.0);
                        }
                    }
                    ShinyKind::GlowingKidsTrophy => {
                        st.story_overlay.set_ep4_trophy_taken(true);
                        st.story_overlay.set_ep4_atrium_unlocked(true);
                        st.ferret
                            .trigger_story_anim(FerretStoryAnim::ProudButtBopDook);
                        if !is_auto {
                            st.audio.play_story_chime(SfxKind::HoardChime, 0.05, -4.0);
                        }
                    }
                },
                StoryEvent::HoardDenStageAdvanced(stage) => {
                    st.main_hoard_den.set_stage(stage);
                    if stage >= 4 {
                        st.story_overlay.set_dome_frosted_shutters_raised(true);
                        force_raise_shutters = true;
                        need_sync_dome_frost = true;
                    }
                    if !is_auto {
                        let pitch = (f32::from(stage) - 1.0) * 0.05;
                        st.audio
                            .play_story_chime(SfxKind::ActivityChime, pitch, -4.0);
                    }
                }
                StoryEvent::BiomeShifted {
                    episode: EpisodeId::Ep4,
                    ..
                } => {
                    st.vehicles.set_rail_schedule_state(
                        RailLoopId::MegalopolisLoop,
                        RailScheduleState::DerailedFestive,
                    );
                    st.story_overlay.set_ep4_atrium_unlocked(true);
                }
                StoryEvent::EpisodeCompleted(ep) => {
                    match ep {
                        EpisodeId::Ep1 => {
                            ep1_done = true;
                            st.last_ep1_dog_gate_open = true;
                            st.story_overlay.set_ep1_dog_gate_open(true);
                            st.stray_dog.set_clip(DogAnimClip::HappyTailWag);
                            st.npcs.set_story_local_act(
                                StoryLocalId::LookoutRanger,
                                Some(StoryActKind::FetchToss),
                            );
                        }
                        EpisodeId::Ep2 => {
                            st.ability_vfx
                                .juice
                                .emit_decibel_needle_pop(st.ep2_perfection_points.decibel_pos);
                            st.camera.add_shake(DECIBEL_POP_SHAKE_AMOUNT);
                            st.story_overlay.set_ep2_skate_barricade_open(true);
                            st.npcs.set_story_local_act(
                                StoryLocalId::HoaPresident,
                                Some(StoryActKind::SheepishGrin),
                            );
                            st.npcs.set_story_local_act(
                                StoryLocalId::SkateParkKid,
                                Some(StoryActKind::SkateOllieWhoop),
                            );
                        }
                        EpisodeId::Ep3 => {
                            st.story_overlay.set_ep3_vault_open(true);
                            st.npcs.set_story_local_act(
                                StoryLocalId::MuseumCurator,
                                Some(StoryActKind::CrayonSlipAndLaugh),
                            );
                            need_sync_bots = true;
                        }
                        EpisodeId::Ep4 => {
                            st.story_overlay.set_ep4_atrium_unlocked(true);
                        }
                    }
                    if !is_auto {
                        st.audio
                            .play_story_chime(SfxKind::LandmarkFanfare, 0.0, -4.0);
                    }
                }
                StoryEvent::PaLineQueued(PaLineId::Line3) => {
                    if !ep1_done {
                        st.npcs.set_story_local_act(
                            StoryLocalId::LookoutRanger,
                            Some(StoryActKind::ClipboardDrop),
                        );
                    }
                }
                StoryEvent::PaLineQueued(PaLineId::Line9) => {
                    need_sync_bots = true;
                }
                StoryEvent::PaLineQueued(PaLineId::Line10) => {
                    need_sync_ep3_vault = true;
                }
                StoryEvent::PaLineQueued(PaLineId::Line12) => {
                    st.story_overlay.set_ep4_turnstile_jammed(true);
                }
                StoryEvent::PaLineQueued(PaLineId::Line15 | PaLineId::Line16) => {
                    need_sync_dome_frost = true;
                }
                StoryEvent::SecretRelicNod(_) => {
                    if !is_auto {
                        st.audio.play_story_chime(SfxKind::RelicPickup, 0.04, -3.5);
                    }
                }
                StoryEvent::ClimaxBeatEntered(beat) => match beat {
                    ClimaxBeat::Beat1 => {
                        need_sync_climax_dome = true;
                    }
                    ClimaxBeat::Beat2 => {
                        need_sync_bots = true;
                        st.npcs.set_story_local_act(
                            StoryLocalId::Founder,
                            Some(StoryActKind::CardiganBackStep),
                        );
                    }
                    ClimaxBeat::Beat3 => {
                        let dump_pos = st.climax_dome.world_points().vent_dump_pos;
                        st.climax_dome.trigger_vent_dump();
                        st.ability_vfx.juice.emit_vent_dump_cloud(dump_pos);
                        st.cleaning_bots.trigger_vent_dump_panic();
                    }
                    ClimaxBeat::Beat4 => {
                        let desk_pos = st.climax_dome.world_points().desk_pos;
                        st.climax_dome.open_desk_drawer();
                        st.ability_vfx.juice.emit_desk_drawer_pop(desk_pos);
                        st.ferret.trigger_story_anim(FerretStoryAnim::NoseStickerFlap);
                        if !is_auto {
                            st.audio.play_story_chime(
                                SfxKind::HoardChime,
                                BEAT4_DRAWER_CHIME_PITCH,
                                BEAT4_DRAWER_CHIME_DB,
                            );
                        }
                    }
                    ClimaxBeat::Beat5 => {
                        let ramp_pos = st.climax_dome.world_points().ramp_pos;
                        st.ability_vfx.juice.emit_trophy_launch_trail(ramp_pos);
                        st.camera.add_fov_punch(BEAT5_LAUNCH_FOV_PUNCH_DEG);
                        st.ferret.trigger_story_anim(FerretStoryAnim::TrophyPunt);
                    }
                    ClimaxBeat::Beat6 => {
                        st.npcs.set_story_local_act(
                            StoryLocalId::Founder,
                            Some(StoryActKind::ClipboardDropReveal),
                        );
                        st.beat6_active = true;
                        st.beat6_orbit_entered = false;
                    }
                    ClimaxBeat::Beat7 => {
                        if !shatter_handled {
                            shatter_handled = true;
                            let console_pos = st.climax_dome.world_points().console_pos;
                            st.climax_dome.shatter_console();
                            st.ability_vfx.juice.emit_story_shatter_finale(console_pos);
                            st.camera.add_shake(CLIMAX_SHATTER_SHAKE_AMOUNT);
                            st.camera.notify_console_impact();
                            st.beat6_active = false;
                            st.beat6_orbit_entered = false;
                            st.story_overlay.set_dome_frosted_shutters_raised(false);
                            need_sync_dome_frost = true;
                        }
                    }
                    ClimaxBeat::Beat8 => {
                        if !postgame_handled {
                            postgame_handled = true;
                            st.climax_dome.set_postgame_dressing(true);
                            st.story_overlay.apply_postgame_celebration_unlock();
                            st.cleaning_bots.set_postgame_party(true);
                            st.npcs.set_story_local_act(
                                StoryLocalId::Founder,
                                Some(StoryActKind::PostGameTrophySit),
                            );
                            need_sync_bots = true;
                            need_sync_dome_frost = true;
                        }
                    }
                },
                StoryEvent::DomeConsoleShattered => {
                    if !shatter_handled {
                        shatter_handled = true;
                        let console_pos = st.climax_dome.world_points().console_pos;
                        st.climax_dome.shatter_console();
                        st.ability_vfx.juice.emit_story_shatter_finale(console_pos);
                        st.camera.add_shake(CLIMAX_SHATTER_SHAKE_AMOUNT);
                        st.camera.notify_console_impact();
                        st.beat6_active = false;
                        st.beat6_orbit_entered = false;
                        st.story_overlay.set_dome_frosted_shutters_raised(false);
                        need_sync_dome_frost = true;
                    }
                    if !is_auto {
                        st.audio.play_story_chime(SfxKind::GlassShatter, 0.0, -3.5);
                    }
                }
                StoryEvent::PostGameStarted => {
                    if !postgame_handled {
                        postgame_handled = true;
                        st.climax_dome.set_postgame_dressing(true);
                        st.story_overlay.apply_postgame_celebration_unlock();
                        st.cleaning_bots.set_postgame_party(true);
                        st.npcs.set_story_local_act(
                            StoryLocalId::Founder,
                            Some(StoryActKind::PostGameTrophySit),
                        );
                        need_sync_bots = true;
                        need_sync_dome_frost = true;
                    }
                    if !is_auto {
                        st.audio
                            .play_story_chime(SfxKind::LandmarkFanfare, 0.0, -4.0);
                    }
                }
                _ => {}
            }
        }
        if postgame_handled {
            st.npcs.set_biome_moods(st.story.biome_moods());
            st.story.flush_save();
        }
        if need_sync_climax_dome {
            st.climax_dome.sync_from_story(
                st.story.is_climax_vent_dumped(),
                st.story.is_climax_drawer_open(),
                st.story.is_climax_console_shattered(),
                st.story.is_postgame_sandbox(),
            );
        }
        if need_sync_ep3_vault {
            st.story_overlay
                .set_ep3_vault_open(st.story.is_ep3_vault_open());
        }
        if need_sync_bots {
            Self::sync_story_bots(st, Vector3::new(fpos_arr[0], fpos_arr[1], fpos_arr[2]));
        }
        if need_sync_dome_frost {
            st.story_overlay.set_dome_frosted_shutters_raised(
                force_raise_shutters || st.story.is_preclimax_dome_locked(),
            );
            Self::sync_story_shader_globals(st);
        }
        if should_autosave
            && !is_auto
            && !st.is_script_run
            && !st.multiplayer.is_connected_or_hosting()
        {
            let snap = Self::build_save_snapshot(st);
            if let Err(err) = save_slot_to_user_dir(SaveSlotId::Autosave, &snap) {
                godot_error!("Autosave write failed: {err}");
            } else {
                st.save_summaries[SaveSlotId::Autosave.index()] =
                    SaveSlotSummary::from_save_data(SaveSlotId::Autosave, &snap, false);
            }
        }
    }

    fn resync_story_world_state(st: &mut GameState) {
        let ep1_gate_open = st.story.is_ep1_dog_gate_open();
        let ep1_completed = st.story.state().episodes_completed[EpisodeId::Ep1.index()];
        st.last_ep1_dog_gate_open = ep1_gate_open;
        st.story_overlay.set_ep1_dog_gate_open(ep1_gate_open);

        let ep2_barricade_open = st.story.is_ep2_skate_barricade_open();
        let ep2_cloche_popped = st.story.is_ep2_cloche_popped();
        let ep2_completed = st.story.state().episodes_completed[EpisodeId::Ep2.index()];
        st.story_overlay
            .set_ep2_skate_barricade_open(ep2_barricade_open);
        st.story_overlay.set_ep2_cloche_popped(ep2_cloche_popped);

        let ep3_completed = st.story.state().episodes_completed[EpisodeId::Ep3.index()];
        st.story_overlay
            .set_ep3_vault_open(st.story.is_ep3_vault_open());
        st.story_overlay
            .set_ep3_photo_taken(st.story.is_ep3_photo_taken());
        st.npcs.set_story_local_act(
            StoryLocalId::MuseumCurator,
            Some(if ep3_completed {
                StoryActKind::CrayonSlipAndLaugh
            } else {
                StoryActKind::WhiteGlovePose
            }),
        );

        let ep4_turnstile_jammed = st.story.is_ep4_turnstile_jammed();
        let ep4_rail_derailed = st.story.is_ep4_rail_derailed();
        let ep4_trophy_taken = st.story.is_ep4_trophy_taken();
        let preclimax_dome_locked = st.story.is_preclimax_dome_locked();
        st.story_overlay
            .set_ep4_turnstile_jammed(ep4_turnstile_jammed);
        st.story_overlay
            .set_ep4_atrium_unlocked(ep4_rail_derailed || ep4_trophy_taken);
        st.story_overlay.set_ep4_trophy_taken(ep4_trophy_taken);
        st.story_overlay
            .set_dome_frosted_shutters_raised(preclimax_dome_locked);
        st.vehicles.set_rail_schedule_state(
            RailLoopId::MegalopolisLoop,
            if ep4_rail_derailed {
                RailScheduleState::DerailedFestive
            } else {
                RailScheduleState::OnTime
            },
        );

        let climax_phase = st.story.state().phase;
        let climax_postgame = st.story.is_postgame_sandbox();
        st.climax_dome.sync_from_story(
            st.story.is_climax_vent_dumped(),
            st.story.is_climax_drawer_open(),
            st.story.is_climax_console_shattered(),
            climax_postgame,
        );
        st.beat6_active = matches!(climax_phase, StoryPhase::Climax(ClimaxBeat::Beat6));
        st.beat6_orbit_entered = false;
        st.npcs.set_story_local_act(
            StoryLocalId::Founder,
            founder_act_for_phase(climax_phase),
        );

        st.main_hoard_den.set_stage(st.story.state().hoard_den_stage);
        let dog_pos = if ep1_completed {
            st.ep1_lookout_points.ranger_pos
        } else {
            st.ep1_lookout_points.dog_start_pos
        };
        let to_ranger = st.ep1_lookout_points.ranger_pos - dog_pos;
        let dog_yaw = if to_ranger.length_squared() > 1e-4 {
            to_ranger.x.atan2(to_ranger.z)
        } else {
            0.0
        };
        st.stray_dog.set_active(true, dog_pos, dog_yaw);
        st.stray_dog.set_clip(if ep1_completed {
            DogAnimClip::HappyTailWag
        } else if ep1_gate_open {
            DogAnimClip::EchoChase
        } else {
            DogAnimClip::TreelineLurk
        });
        st.npcs.set_story_local_act(
            StoryLocalId::LookoutRanger,
            Some(lookout_ranger_act(
                ep1_completed,
                st.story.was_trigger_fired("T_EP1_CLIPBOARD"),
            )),
        );
        st.npcs.set_story_local_act(
            StoryLocalId::HoaPresident,
            Some(hoa_president_act(ep2_completed)),
        );
        st.npcs.set_story_local_act(
            StoryLocalId::SkateParkKid,
            ep2_completed.then_some(StoryActKind::SkateOllieWhoop),
        );
        let story_moods = st.story.biome_moods();
        st.npcs.set_biome_moods(story_moods);
        if climax_postgame {
            st.story_overlay.apply_postgame_celebration_unlock();
            st.cleaning_bots.set_postgame_party(true);
        } else {
            st.story_overlay.apply_biome_moods(story_moods);
            st.cleaning_bots.set_postgame_party(false);
        }
        Self::sync_story_bots(st, st.ferret.pos());
        Self::sync_story_shader_globals(st);
    }

    fn find_soft_look_target(st: &GameState, fpos: Vector3) -> Option<[f32; 3]> {
        if let Some(sp) = st.pa_system.active_speaker_pos()
            && (sp - fpos).length_squared() <= SOFT_LOOK_PA_RADIUS_SQ_M
        {
            return Some([sp.x, sp.y, sp.z]);
        }
        let shinies = &st.story.state().shinies_collected;
        let candidates = [
            (ShinyKind::RustySoupLadle, st.ep1_lookout_points.ladle_pos),
            (ShinyKind::CrackedTeacup, st.ep2_perfection_points.cloche_pos),
            (ShinyKind::OldPhoto, st.ep3_museum_points.photo_pos),
            (ShinyKind::GlowingKidsTrophy, st.ep4_mega_points.trophy_pos),
        ];
        let mut best_pos: Option<[f32; 3]> = None;
        let mut best_d_sq = SOFT_LOOK_SHINY_RADIUS_SQ_M;
        for (kind, pos) in candidates {
            if shinies[kind.index()] {
                continue;
            }
            let d_sq = (pos - fpos).length_squared();
            if d_sq <= best_d_sq {
                best_d_sq = d_sq;
                best_pos = Some([pos.x, pos.y, pos.z]);
            }
        }
        best_pos
    }

    fn sync_story_shader_globals(st: &mut GameState) {
        let (madness, frost, celebration) = st.story.shader_global_targets();
        let mut rs = RenderingServer::singleton();
        if madness
            .iter()
            .zip(st.last_biome_madness.iter())
            .any(|(a, b)| (a - b).abs() > STORY_SHADER_EPS)
        {
            st.last_biome_madness = madness;
            rs.global_shader_parameter_set(
                &st.shader_globals.biome_madness,
                &Vector4::new(madness[0], madness[1], madness[2], madness[3]).to_variant(),
            );
        }
        if (frost - st.last_dome_frost).abs() > STORY_SHADER_EPS {
            st.last_dome_frost = frost;
            rs.global_shader_parameter_set(&st.shader_globals.dome_frost, &frost.to_variant());
        }
        if (celebration - st.last_story_celebration).abs() > STORY_SHADER_EPS {
            st.last_story_celebration = celebration;
            rs.global_shader_parameter_set(
                &st.shader_globals.story_celebration,
                &celebration.to_variant(),
            );
        }
    }

    fn has_master_low_pass_filter() -> bool {
        let server = AudioServer::singleton();
        if server.get_bus_count() <= 0 {
            return false;
        }
        let count = server.get_bus_effect_count(0);
        for idx in 0..count {
            if server
                .get_bus_effect(0, idx)
                .is_some_and(|e| e.try_cast::<AudioEffectLowPassFilter>().is_ok())
            {
                return true;
            }
        }
        false
    }

    fn update_dynamic_shader_globals(names: &ShaderGlobalNames, world_secs: f64) {
        let wind_strength = INITIAL_WIND_STRENGTH
            + WIND_STRENGTH_SWAY_AMP * (world_secs * WIND_STRENGTH_SWAY_FREQ).sin() as f32;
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

    fn step_shader_prewarm(st: &mut GameState, viewport_rid: Option<Rid>) {
        if let Some(rig) = &mut st.prewarm_rig {
            rig.align_to_camera(&st.camera.camera);
        }
        st.prewarm_frames = st.prewarm_frames.saturating_add(1);
        let current_compiles = st.perf_collector.sample_boot_pipeline_compiles();
        let compile_delta = current_compiles.saturating_sub(st.prewarm_last_compiles);
        st.prewarm_last_compiles = current_compiles;

        match classify_prewarm_step(st.prewarm_frames, compile_delta) {
            PrewarmStepAction::WarmPointLight | PrewarmStepAction::Settle => return,
            PrewarmStepAction::WarmAreaLight => {
                if let Some(rig) = &mut st.prewarm_rig {
                    rig.enable_area_omni_size();
                }
                return;
            }
            PrewarmStepAction::TeardownCluster => {
                if let Some(rig) = st.prewarm_rig.take() {
                    rig.shutdown();
                }
                st.hud.set_prewarm_active(false);
                st.underwater.set_prewarm_active(false);
                return;
            }
            PrewarmStepAction::Finish => {}
        }

        if let Some(rig) = st.prewarm_rig.take() {
            rig.shutdown();
        }
        st.hud.set_prewarm_active(false);
        st.underwater.set_prewarm_active(false);
        st.prewarm_done = true;

        // Baseline compile counters AFTER prewarm + post-teardown settle so steady-state
        // delta tracking measures 0 on frame 1 without enabling GPU timestamps when F3 is Off.
        st.perf_collector.reset_deltas();
        let boot_compiles = st.perf_collector.sample_boot_pipeline_compiles();
        let telemetry_active = st.smoke_mode
            || st.bench_runner.is_some()
            || st.debug_overlay.mode() != DebugOverlayMode::Off;
        st.perf_collector
            .set_measure_render_time(viewport_rid, telemetry_active);
        if let Some(runner) = &mut st.bench_runner {
            runner.set_boot_shader_compiles(boot_compiles);
        }
        if let Some(s) = st.prewarm_stats {
            godot_print!(
                "Shader prewarm complete: ticks={} boot_compiles={} visual_nodes={} (palette_sigs={} meshes={} multimeshes={} special={})",
                st.prewarm_frames,
                boot_compiles,
                s.total_visual_nodes(),
                s.unique_palette_signatures,
                s.mesh_nodes,
                s.multimesh_nodes,
                s.special_nodes,
            );
        } else {
            godot_print!(
                "Shader prewarm complete: ticks={} boot_compiles={}",
                st.prewarm_frames,
                boot_compiles
            );
        }
    }

    fn world_counts(st: &GameState) -> WorldCounts {
        let bstats = st.streamer.building_stream_stats();
        WorldCounts {
            chunks: st.streamer.loaded_chunk_count() as u32,
            landmarks: st.streamer.loaded_landmark_count() as u32,
            props: st.props.props.len() as u32,
            npcs: st.npcs.npcs.len() as u32,
            ragdolls: st.npcs.active_ragdoll_count() as u32 + u32::from(st.ferret.is_ragdolled()),
            particles: (st.ferret.particle_count() + st.ability_vfx.juice.active_particle_count())
                as u32,
            registered_buildings: bstats.registered_buildings as u32,
            loaded_buildings: bstats.loaded_buildings as u32,
            loaded_floors: bstats.loaded_floors as u32,
            cached_floor_scenes: bstats.cached_floor_scenes as u32,
            total_realized_floors: bstats.total_realized_floors as u32,
            active_interior_lights: bstats.active_interior_lights as u32,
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

    #[inline]
    fn is_gameplay_paused(st: &GameState) -> bool {
        !st.multiplayer.is_connected_or_hosting()
            && (st.menus.is_open()
                || st.controls_menu.is_visible()
                || st.controls_return_target.is_some())
    }

    fn sync_menu_pause_and_audio(st: &mut GameState, pause_for_menu: bool) {
        let allow_pause = pause_for_menu && !st.multiplayer.is_connected_or_hosting();
        Self::set_physics_paused(st, allow_pause);
        st.pa_system.set_paused(allow_pause);
        st.music.set_menu_ducked(pause_for_menu);
    }

    fn enter_ragdoll_clean(st: &mut GameState, impulse: Vector3) {
        Self::clear_grabs(st);
        if st.ferret.enter_ragdoll(impulse).is_some() {
            st.prev_vehicle_pos = None;
            st.last_rider_vel = Vector3::ZERO;
            st.last_mounted_is_trick_ride = false;
            st.last_trick_in_air = false;
            st.last_trick_combo_count = 0;
            st.last_trick_hint = None;
        }
    }

    fn reset_transient_gameplay_state(st: &mut GameState) {
        st.was_in_museum_vent = false;
        st.was_in_lighthouse_vent = false;
        st.was_in_dome_vent = false;
        st.soft_look_cooldown_secs = 0.0;
        st.last_rider_vel = Vector3::ZERO;
        st.queued_tailwhip = false;
        st.v_hold_secs = 0.0;
        st.v_hold_detonated = false;
        st.ability_vfx.clear_mp_events();
        st.chaos.clear_mp_stunts();
    }

    fn cancel_unequipped_abilities(st: &mut GameState) {
        let mask = st.ferret.gear.equipped_mask();
        gear_actions::cancel_active_ability_effects(
            &mut st.ferret,
            &mut st.props,
            &mut st.npcs,
            &mut st.time_stop_queue,
            &mut st.ability_vfx,
            mask,
        );
    }

    fn update_camera_collision_ray(
        st: &mut GameState,
        dt: f32,
        fpos: Vector3,
        host: &Gd<Node3D>,
    ) {
        let mut rid_buf = std::mem::take(&mut st.cam_exclude_rids_scratch);
        rid_buf.clear();
        let cam_exclude_rid = if let Some(idx) = st.ferret.mounted_vehicle_idx {
            st.vehicles.mounted_vehicle_rids(idx, &mut rid_buf);
            st.vehicles.mounted_vehicle_rid(idx)
        } else {
            None
        };
        st.camera.set_excluded_rids(&rid_buf);
        st.camera
            .update_collision_ray(dt, fpos, host, cam_exclude_rid);
        st.cam_exclude_rids_scratch = rid_buf;
    }

    const fn story_phase_to_net_code(phase: StoryPhase) -> u8 {
        match phase {
            StoryPhase::Onboarding => 0,
            StoryPhase::EpisodePlay => 1,
            StoryPhase::PreClimaxReveal => 2,
            StoryPhase::Climax(ClimaxBeat::Beat1) => 3,
            StoryPhase::Climax(ClimaxBeat::Beat2) => 4,
            StoryPhase::Climax(ClimaxBeat::Beat3) => 5,
            StoryPhase::Climax(ClimaxBeat::Beat4) => 6,
            StoryPhase::Climax(ClimaxBeat::Beat5) => 7,
            StoryPhase::Climax(ClimaxBeat::Beat6) => 8,
            StoryPhase::Climax(ClimaxBeat::Beat7) => 9,
            StoryPhase::Climax(ClimaxBeat::Beat8) => 10,
            StoryPhase::PostGameSandbox => 11,
        }
    }

    fn build_story_world_net_snapshot(st: &GameState) -> StoryWorldNetSnapshot {
        let mut sync = WorldStorySyncSnapshot::default_order();
        st.story_overlay.export_sync_state(&mut sync);
        st.climax_dome.export_sync_state(&mut sync);
        st.main_hoard_den.export_sync_state(&mut sync);

        let mut barrier_mask = 0_u8;
        if sync.ep1_dog_gate_open {
            barrier_mask |= STORY_BARRIER_EP1_DOG_GATE;
        }
        if sync.ep2_skate_barricade_open {
            barrier_mask |= STORY_BARRIER_EP2_SKATE;
        }
        if sync.ep2_cloche_popped {
            barrier_mask |= STORY_BARRIER_EP2_CLOCHE;
        }
        if sync.ep3_vault_open {
            barrier_mask |= STORY_BARRIER_EP3_VAULT;
        }
        if sync.ep3_photo_taken {
            barrier_mask |= STORY_BARRIER_EP3_PHOTO;
        }
        if sync.ep4_turnstile_jammed {
            barrier_mask |= STORY_BARRIER_EP4_TURNSTILE;
        }
        if sync.ep4_atrium_unlocked {
            barrier_mask |= STORY_BARRIER_EP4_ATRIUM;
        }
        if sync.ep4_trophy_taken {
            barrier_mask |= STORY_BARRIER_EP4_TROPHY;
        }

        let mut climax_flags = 0_u8;
        if sync.dome_frosted_shutters_raised {
            climax_flags |= STORY_CLIMAX_DOME_SHUTTERS;
        }
        if sync.climax_vent_dumped {
            climax_flags |= STORY_CLIMAX_VENT_DUMPED;
        }
        if sync.climax_drawer_open {
            climax_flags |= STORY_CLIMAX_DRAWER_OPEN;
        }
        if sync.climax_console_shattered {
            climax_flags |= STORY_CLIMAX_CONSOLE_SHATTERED;
        }
        if sync.climax_postgame_dressing {
            climax_flags |= STORY_CLIMAX_POSTGAME_DRESSING;
        }

        let story_state = st.story.state();
        let mut biome_moods = [0_u8; EPISODE_COUNT];
        for (dst, &mood) in biome_moods.iter_mut().zip(story_state.biome_moods.iter()) {
            *dst = biome_mood_to_u8(mood);
        }
        let mut shinies_collected_mask = 0_u8;
        let mut shinies_deposited_mask = 0_u8;
        for idx in 0..4 {
            if story_state.shinies_collected[idx] {
                shinies_collected_mask |= 1_u8 << idx;
            }
            if story_state.shinies_deposited[idx] {
                shinies_deposited_mask |= 1_u8 << idx;
            }
        }

        let act = st.activities.to_save_data();
        let mut trophies_mask = 0_u32;
        for (idx, &found) in act.trophies_found.iter().enumerate() {
            if found && idx < 32 {
                trophies_mask |= 1_u32 << idx;
            }
        }
        let mut rings_mask = 0_u32;
        for (idx, &cleared) in act.rings_cleared.iter().enumerate() {
            if cleared && idx < 32 {
                rings_mask |= 1_u32 << idx;
            }
        }
        let mut secrets_mask = 0_u16;
        for (idx, &found) in act.secret_relics_found.iter().enumerate() {
            if found && idx < 16 {
                secrets_mask |= 1_u16 << idx;
            }
        }

        StoryWorldNetSnapshot {
            phase: Self::story_phase_to_net_code(story_state.phase),
            biome_moods,
            hoard_den_stage: sync.hoard_den_stage.min(4),
            episode_barrier_mask: barrier_mask,
            climax_flags,
            shinies_collected_mask,
            shinies_deposited_mask,
            trophies_mask,
            rings_mask,
            secrets_mask,
        }
        .sanitized()
    }

    fn apply_story_world_net_snapshot(st: &mut GameState, net_snap: &StoryWorldNetSnapshot) {
        let clean = net_snap.sanitized();
        let mut sync = WorldStorySyncSnapshot::default_order();
        for lm in LandmarkId::ALL {
            let ep_idx = episode_for_landmark(lm).index();
            sync.landmark_moods[lm as usize] = clean.biome_moods[ep_idx];
        }
        sync.ep1_dog_gate_open = (clean.episode_barrier_mask & STORY_BARRIER_EP1_DOG_GATE) != 0;
        sync.ep2_skate_barricade_open = (clean.episode_barrier_mask & STORY_BARRIER_EP2_SKATE) != 0;
        sync.ep2_cloche_popped = (clean.episode_barrier_mask & STORY_BARRIER_EP2_CLOCHE) != 0;
        sync.ep3_vault_open = (clean.episode_barrier_mask & STORY_BARRIER_EP3_VAULT) != 0;
        sync.ep3_photo_taken = (clean.episode_barrier_mask & STORY_BARRIER_EP3_PHOTO) != 0;
        sync.ep4_turnstile_jammed =
            (clean.episode_barrier_mask & STORY_BARRIER_EP4_TURNSTILE) != 0;
        sync.ep4_atrium_unlocked = (clean.episode_barrier_mask & STORY_BARRIER_EP4_ATRIUM) != 0;
        sync.ep4_trophy_taken = (clean.episode_barrier_mask & STORY_BARRIER_EP4_TROPHY) != 0;
        sync.dome_frosted_shutters_raised = (clean.climax_flags & STORY_CLIMAX_DOME_SHUTTERS) != 0;
        sync.climax_vent_dumped = (clean.climax_flags & STORY_CLIMAX_VENT_DUMPED) != 0;
        sync.climax_drawer_open = (clean.climax_flags & STORY_CLIMAX_DRAWER_OPEN) != 0;
        sync.climax_console_shattered = (clean.climax_flags & STORY_CLIMAX_CONSOLE_SHATTERED) != 0;
        sync.climax_postgame_dressing = (clean.climax_flags & STORY_CLIMAX_POSTGAME_DRESSING) != 0;
        sync.hoard_den_stage = clean.hoard_den_stage;

        st.story_overlay.apply_sync_state(&sync);
        st.climax_dome.apply_sync_state(&sync);
        st.main_hoard_den.apply_sync_state(&sync);

        let moods = std::array::from_fn(|i| biome_mood_from_u8(clean.biome_moods[i]));
        st.npcs.set_biome_moods(&moods);
        st.vehicles.set_rail_schedule_state(
            RailLoopId::MegalopolisLoop,
            if sync.ep4_atrium_unlocked {
                RailScheduleState::DerailedFestive
            } else {
                RailScheduleState::OnTime
            },
        );
        st.cleaning_bots
            .set_postgame_party(sync.climax_postgame_dressing);
        let mut madness = [0.0_f32; EPISODE_COUNT];
        for i in 0..EPISODE_COUNT {
            madness[i] = if clean.biome_moods[i] == 0 { 0.0 } else { 1.0 };
        }
        let frost = if sync.dome_frosted_shutters_raised && !sync.climax_console_shattered {
            1.0
        } else {
            0.0
        };
        let celeb = if sync.climax_postgame_dressing || clean.phase == 11 {
            1.0
        } else {
            0.0
        };
        st.last_biome_madness = madness;
        st.last_dome_frost = frost;
        st.last_story_celebration = celeb;
        Self::push_story_shader_globals(&st.shader_globals, madness, frost, celeb);
    }

    fn mp_flush_ability_events(st: &mut GameState) {
        let mut events = std::mem::take(&mut st.mp_ability_events_scratch);
        events.clear();
        st.ability_vfx.drain_mp_events(&mut events);
        if st.multiplayer.is_connected_or_hosting() {
            for ev in events.drain(..) {
                st.multiplayer
                    .send_gameplay_event(GameplayNetEvent::AbilityTriggered {
                        gear_idx: ev.gear_idx,
                        pos_m: ev.pos,
                        yaw_rad: ev.yaw_rad,
                    });
                if let Some((center, radius_m, power_mps)) = ev.radial_blast {
                    Self::mp_broadcast_radial_impulse(
                        st,
                        Vector3::new(center[0], center[1], center[2]),
                        radius_m,
                        power_mps,
                    );
                }
            }
        }
        st.mp_ability_events_scratch = events;
    }

    fn mp_role_label(role: SessionRole) -> &'static str {
        match role {
            SessionRole::Offline => "offline",
            SessionRole::Host => "host",
            SessionRole::Connecting => "connecting",
            SessionRole::Client => "client",
        }
    }

    fn mp_map_gear_slots(st: &GameState) -> [u16; GEAR_SLOT_COUNT] {
        let mut out = [EMPTY_GEAR_SLOT; GEAR_SLOT_COUNT];
        for (idx, &slot) in GearSlot::ALL.iter().enumerate().take(GEAR_SLOT_COUNT) {
            out[idx] = st
                .ferret
                .gear
                .equipped_in_slot(slot)
                .map_or(EMPTY_GEAR_SLOT, |kind| kind as u16);
        }
        out
    }

    fn mp_local_appearance(st: &GameState) -> PlayerAppearance {
        PlayerAppearance {
            name: sanitize_player_name(&st.mp_prefs.player_name),
            color_idx: clamp_color_idx(st.mp_prefs.color_idx),
            equipped_gear: Self::mp_map_gear_slots(st),
        }
    }

    fn mp_save_prefs(st: &GameState) {
        if let Err(err) = st.mp_prefs.save_to_user_dir() {
            godot_error!("multiplayer_prefs.cfg save failed: {err}");
        }
    }

    fn mp_start_host(
        st: &mut GameState,
        port: u16,
        max_players: u8,
        player_name: &str,
        color_idx: u8,
    ) -> Result<u16, String> {
        st.mp_prefs.player_name = sanitize_player_name(player_name);
        st.mp_prefs.color_idx = clamp_color_idx(color_idx);
        st.mp_prefs.last_port = if port == 0 { DEFAULT_MP_PORT } else { port };
        Self::mp_save_prefs(st);
        let appearance = Self::mp_local_appearance(st);
        let clamped_max = max_players.clamp(2, MAX_PLAYERS as u8);
        let bound_port = st
            .multiplayer
            .start_host(st.mp_prefs.last_port, clamped_max, appearance)?;
        st.remote_ferrets.clear();
        st.mp_samples_scratch.clear();
        st.mp_hud_friends_scratch.clear();
        st.mp_elev_last_sent.clear();
        st.mp_last_world_state_sent = None;
        st.mp_cached_max_players = clamped_max;
        st.mp_cached_ping_ms = 0;
        st.mp_world_clock_snap_pending = false;
        st.mp_clock_drift_secs = 0.0;
        st.last_synced_gear_mask = st.ferret.gear.equipped_mask().words();
        st.chaos.clear_mp_stunts();
        st.ability_vfx.clear_mp_events();
        st.elevators.set_remote_controlled(false);
        st.story.set_mp_save_isolated(true);
        Self::set_physics_paused(st, false);
        Ok(bound_port)
    }

    fn mp_start_join(
        st: &mut GameState,
        target: &str,
        player_name: &str,
        color_idx: u8,
    ) -> Result<(), String> {
        st.mp_prefs.player_name = sanitize_player_name(player_name);
        st.mp_prefs.color_idx = clamp_color_idx(color_idx);
        st.mp_prefs.last_target = target.trim().to_string();
        Self::mp_save_prefs(st);
        let appearance = Self::mp_local_appearance(st);
        st.multiplayer.start_join(target.trim(), appearance)?;
        st.remote_ferrets.clear();
        st.mp_samples_scratch.clear();
        st.mp_hud_friends_scratch.clear();
        st.mp_elev_last_sent.clear();
        st.mp_last_world_state_sent = None;
        st.mp_world_clock_snap_pending = false;
        st.mp_clock_drift_secs = 0.0;
        st.last_synced_gear_mask = st.ferret.gear.equipped_mask().words();
        st.chaos.clear_mp_stunts();
        st.ability_vfx.clear_mp_events();
        Ok(())
    }

    fn mp_disconnect(st: &mut GameState) {
        st.multiplayer.disconnect();
        st.multiplayer.stop_lan_discovery();
        st.remote_ferrets.clear();
        st.mp_samples_scratch.clear();
        st.mp_hud_friends_scratch.clear();
        st.mp_peer_ids_scratch.clear();
        st.mp_elev_last_sent.clear();
        st.mp_elev_samples_scratch.clear();
        st.mp_elev_net_scratch.clear();
        st.mp_last_world_state_sent = None;
        st.mp_cached_ping_ms = 0;
        st.mp_world_clock_snap_pending = false;
        st.mp_clock_drift_secs = 0.0;
        st.chaos.clear_mp_stunts();
        st.ability_vfx.clear_mp_events();
        st.elevators.set_remote_controlled(false);
        st.story.set_mp_save_isolated(false);
        st.hud.set_multiplayer_status(false, false, 0, 0, 0, &[]);
    }

    fn mp_warp_to_peer(st: &mut GameState, peer_id: PlayerId) -> bool {
        let pos_opt = st.remote_ferrets.peer_pos(peer_id).or_else(|| {
            st.multiplayer
                .remote_peer_pos(peer_id)
                .map(|p| Vector3::new(p[0], p[1], p[2]))
        });
        let Some(pos) = pos_opt else {
            return false;
        };
        if st.ferret.mounted_vehicle_idx.is_some() {
            st.ferret.set_mounted_vehicle(None);
            st.prev_vehicle_pos = None;
            st.last_rider_vel = Vector3::ZERO;
            st.last_mounted_is_trick_ride = false;
            st.last_trick_in_air = false;
            st.last_trick_combo_count = 0;
            st.last_trick_hint = None;
        }
        if st.ferret.is_ragdolled() {
            st.ferret.recover_from_ragdoll();
        }
        Self::clear_grabs(st);
        let offset_x = if st.streamer.is_pos_in_cave_or_interior(pos) {
            MP_WARP_INTERIOR_OFFSET_M
        } else {
            MP_WARP_LATERAL_OFFSET_M
        };
        Self::teleport_to_exact_or_dry_pos_ex(st, [pos.x + offset_x, pos.y, pos.z], true);
        true
    }

    fn mp_broadcast_radial_impulse(
        st: &mut GameState,
        center: Vector3,
        radius_m: f32,
        power_mps: f32,
    ) {
        if !st.multiplayer.is_active() {
            return;
        }
        st.multiplayer
            .send_gameplay_event(GameplayNetEvent::WorldRadialImpulse {
                center_m: [center.x, center.y, center.z],
                radius_m,
                power_mps,
            });
    }

    fn mp_poll_and_dispatch(st: &mut GameState, dt_secs: f32, _host: &Gd<Node3D>) {
        let mut events = std::mem::take(&mut st.mp_events_scratch);
        events.clear();
        st.multiplayer
            .poll(dt_secs, st.mp_clock_secs, st.mp_world_clock_secs, &mut events);
        let had_events = !events.is_empty();
        for ev in events.drain(..) {
            Self::mp_handle_session_event(st, ev);
        }
        st.mp_events_scratch = events;
        if had_events {
            Self::mp_sync_menu_snapshot(st, true);
        }
    }

    fn mp_handle_session_event(st: &mut GameState, ev: NetSessionEvent) {
        match ev {
            NetSessionEvent::Connected { host_name, .. } => {
                st.last_synced_gear_mask = st.ferret.gear.equipped_mask().words();
                st.chaos.clear_mp_stunts();
                st.ability_vfx.clear_mp_events();
                st.elevators.set_remote_controlled(true);
                st.story.set_mp_save_isolated(true);
                st.mp_world_clock_snap_pending = true;
                st.mp_clock_drift_secs = 0.0;
                Self::set_physics_paused(st, false);
                st.chaos.toast = Some(ToastMessage {
                    title: format!("Joined {host_name}!"),
                    subtitle: "Co-op mayhem active!".to_string(),
                    timer: 3.0,
                    is_celebration: true,
                });
                st.menus
                    .set_status_message(&format!("Connected to {host_name}!"));
                if !Self::is_automated_run(st) {
                    st.audio.play(SfxKind::ActivityChime, 0.0, -5.0);
                }
            }
            NetSessionEvent::Disconnected { reason } => {
                st.remote_ferrets.clear();
                st.mp_samples_scratch.clear();
                st.mp_hud_friends_scratch.clear();
                st.mp_peer_ids_scratch.clear();
                st.mp_elev_last_sent.clear();
                st.mp_last_world_state_sent = None;
                st.mp_cached_ping_ms = 0;
                st.mp_world_clock_snap_pending = false;
                st.mp_clock_drift_secs = 0.0;
                st.chaos.clear_mp_stunts();
                st.ability_vfx.clear_mp_events();
                st.elevators.set_remote_controlled(false);
                st.story.set_mp_save_isolated(false);
                st.hud.set_multiplayer_status(false, false, 0, 0, 0, &[]);
                st.menus
                    .set_status_message(&format!("Disconnected ({reason})."));
                st.chaos.toast = Some(ToastMessage {
                    title: "MULTIPLAYER DISCONNECTED".to_string(),
                    subtitle: reason,
                    timer: 3.0,
                    is_celebration: false,
                });
            }
            NetSessionEvent::ConnectionFailed { reason } => {
                st.remote_ferrets.clear();
                st.mp_samples_scratch.clear();
                st.mp_hud_friends_scratch.clear();
                st.mp_peer_ids_scratch.clear();
                st.mp_elev_last_sent.clear();
                st.mp_last_world_state_sent = None;
                st.mp_cached_ping_ms = 0;
                st.mp_world_clock_snap_pending = false;
                st.mp_clock_drift_secs = 0.0;
                st.chaos.clear_mp_stunts();
                st.ability_vfx.clear_mp_events();
                st.elevators.set_remote_controlled(false);
                st.story.set_mp_save_isolated(false);
                st.hud.set_multiplayer_status(false, false, 0, 0, 0, &[]);
                st.menus
                    .set_status_message(&format!("Connection failed: {reason}"));
            }
            NetSessionEvent::PeerJoined { peer } => {
                if st.multiplayer.role() == SessionRole::Host {
                    let snap = Self::build_story_world_net_snapshot(st);
                    st.multiplayer.send_world_state_to(peer.id, snap);
                    st.mp_last_world_state_sent = Some(snap);
                }
                st.chaos.toast = Some(ToastMessage {
                    title: format!("{} [{}] joined!", peer.name, peer.platform_tag),
                    subtitle: "Another ferret entered the island!".to_string(),
                    timer: 2.8,
                    is_celebration: true,
                });
                if !Self::is_automated_run(st) {
                    st.audio.play(SfxKind::ActivityChime, 0.08, -5.0);
                }
            }
            NetSessionEvent::PeerLeft { name, reason, .. } => {
                st.chaos.toast = Some(ToastMessage {
                    title: format!("{name} left ({reason})"),
                    subtitle: String::new(),
                    timer: 2.4,
                    is_celebration: false,
                });
            }
            NetSessionEvent::PeerAppearanceChanged { .. } => {
                // Visual rig sync reads updated appearance directly via `sample_remote_pose`.
            }
            NetSessionEvent::Gameplay { from_id, event } => {
                Self::mp_handle_gameplay_event(st, from_id, event);
            }
            NetSessionEvent::WorldClockSync { world_secs } => {
                if st.multiplayer.role() == SessionRole::Client && world_secs.is_finite() {
                    if st.mp_world_clock_snap_pending {
                        st.mp_world_clock_snap_pending = false;
                        st.mp_world_clock_secs = world_secs;
                        st.mp_clock_drift_secs = 0.0;
                    } else {
                        st.mp_clock_drift_secs = world_secs - st.mp_world_clock_secs;
                    }
                }
            }
            NetSessionEvent::WorldStateSync { state } => {
                if st.multiplayer.role() == SessionRole::Client {
                    Self::apply_story_world_net_snapshot(st, &state);
                }
            }
            NetSessionEvent::ElevatorStatesSync { states } => {
                if st.multiplayer.role() == SessionRole::Client {
                    let mut samples = std::mem::take(&mut st.mp_elev_samples_scratch);
                    samples.clear();
                    for s in states {
                        samples.push(ElevatorSyncSample {
                            building_idx: s.building_idx,
                            cab_y_m: s.cab_y_m,
                            door_open_frac: s.door_open_frac,
                            target_floor: s.target_floor,
                            phase: s.phase,
                        });
                    }
                    st.elevators.apply_net_states(&samples);
                    st.mp_elev_samples_scratch = samples;
                }
            }
            NetSessionEvent::ElevatorCallRequest {
                from_id: _,
                building_idx,
                floor_idx,
            } => {
                if st.multiplayer.role() == SessionRole::Host {
                    st.elevators
                        .apply_remote_call(building_idx, floor_idx, false);
                }
            }
        }
    }

    fn mp_handle_gameplay_event(
        st: &mut GameState,
        _from_id: PlayerId,
        event: GameplayNetEvent,
    ) {
        match event {
            GameplayNetEvent::Dook { pos_m } => {
                let dpos = Vector3::new(pos_m[0], pos_m[1], pos_m[2]);
                let fpos = st.ferret.pos();
                let dist_sq = fpos.distance_squared_to(dpos);
                if dist_sq <= MP_DOOK_SFX_MAX_DIST_SQ_M {
                    if !Self::is_automated_run(st) {
                        let atten = (dist_sq.sqrt() / MP_DOOK_SFX_MAX_DIST_M) * 14.0;
                        st.audio.play(SfxKind::Dook, 0.08, -4.0 - atten);
                    }
                    st.ferret.spawn_burst(
                        dpos + Vector3::new(0.0, 0.9, 0.0),
                        5,
                        Color::from_rgb(1.0, 0.72, 0.92),
                        3.4,
                        0.09,
                    );
                }
            }
            GameplayNetEvent::ChaosScored { points, label } => {
                st.chaos.award_remote_stunt(&label, points);
            }
            GameplayNetEvent::WorldRadialImpulse {
                center_m,
                radius_m,
                power_mps,
            } => {
                let center = Vector3::new(center_m[0], center_m[1], center_m[2]);
                let r = radius_m.clamp(0.5, 40.0);
                let p = power_mps.clamp(0.0, 48.0);
                st.props.apply_radial_impulse_from_remote_with_freeze(
                    center,
                    r,
                    p,
                    Some(&mut st.time_stop_queue),
                );
                let _ = st.npcs.trigger_ragdoll_in_radius_with_freeze(
                    center,
                    r,
                    p,
                    &mut st.time_stop_queue,
                );
            }
            GameplayNetEvent::PlayerTackle {
                target_id,
                impulse_vel_mps,
            } => {
                if target_id == st.multiplayer.local_id() {
                    let imp = Vector3::new(
                        impulse_vel_mps[0],
                        impulse_vel_mps[1],
                        impulse_vel_mps[2],
                    );
                    Self::enter_ragdoll_clean(st, imp);
                    if !Self::is_automated_run(st) {
                        st.audio.play(SfxKind::NpcYelp, 0.25, -5.0);
                    }
                    st.camera.add_shake(0.28);
                }
            }
            GameplayNetEvent::AbilityTriggered {
                gear_idx,
                pos_m,
                yaw_rad,
            } => {
                let apos = Vector3::new(pos_m[0], pos_m[1], pos_m[2]);
                let dist_sq = st.ferret.pos().distance_squared_to(apos);
                if dist_sq <= MP_DOOK_SFX_MAX_DIST_SQ_M {
                    st.ability_vfx
                        .juice
                        .spawn_remote_ability_vfx(gear_idx, apos, yaw_rad);
                    if !Self::is_automated_run(st) {
                        let atten = (dist_sq.sqrt() / MP_DOOK_SFX_MAX_DIST_M) * 14.0;
                        st.audio.play(SfxKind::MagicChime, 0.10, -7.0 - atten);
                    }
                }
            }
        }
    }

    fn mp_build_local_snapshot(
        st: &GameState,
        sprint: bool,
        jump_held: bool,
    ) -> FerretNetSnapshot {
        let pos = st.ferret.pos();
        let vel = if st.ferret.mounted_vehicle_idx.is_some() {
            st.last_rider_vel
        } else {
            st.ferret.live_velocity()
        };
        let horiz_speed = vel.x.hypot(vel.z);
        let on_floor = st.ferret.is_on_floor();
        let in_water = st.ferret.in_water;
        let is_sliding = st.ferret.is_crouching && on_floor && horiz_speed > MP_SLIDE_MIN_SPEED_MPS;
        let is_jetpack = !on_floor
            && !in_water
            && jump_held
            && st.ferret.gear.is_equipped(GearKind::SodaJetpack)
            && st.ferret.jetpack_fuel > MP_JETPACK_MIN_FUEL;
        let is_glider = !on_floor
            && !in_water
            && jump_held
            && st.ferret.gear.has_glider()
            && vel.y < MP_GLIDER_MIN_FALL_MPS;

        let flags = FerretStateFlags::default()
            .with(FerretStateFlags::ON_FLOOR, on_floor)
            .with(FerretStateFlags::CROUCHING, st.ferret.is_crouching)
            .with(FerretStateFlags::SPRINTING, sprint)
            .with(FerretStateFlags::IN_WATER, in_water)
            .with(FerretStateFlags::UNDERWATER, st.ferret.is_underwater)
            .with(FerretStateFlags::RAGDOLL, st.ferret.is_ragdolled())
            .with(
                FerretStateFlags::GRABBING,
                st.ferret.grabbed_prop_idx.is_some() || st.ferret.grabbed_npc_id.is_some(),
            )
            .with(
                FerretStateFlags::MOUNTED,
                st.ferret.mounted_vehicle_idx.is_some(),
            )
            .with(FerretStateFlags::AIR_FLIPPED, st.ferret.air_flipped)
            .with(FerretStateFlags::JETPACK, is_jetpack)
            .with(FerretStateFlags::SLIDING, is_sliding)
            .with(FerretStateFlags::GLIDER, is_glider)
            .with(
                FerretStateFlags::HAS_SKATES,
                st.ferret.gear.is_equipped(GearKind::YellowRollerSkates),
            );

        let visual_scale = if st.ferret.rig.root.is_instance_valid()
            && st.ferret.rig.root.is_inside_tree()
        {
            let s = st
                .ferret
                .rig
                .root
                .get_global_transform()
                .basis
                .col_a()
                .length();
            if s.is_finite() && s > 0.01 { s } else { 1.0 }
        } else {
            1.0
        };

        let ragdoll_rot_quat = if let Some(r) = &st.ferret.ragdoll
            && r.pelvis.is_instance_valid()
            && r.pelvis.is_inside_tree()
        {
            let q = r.pelvis.get_global_transform().basis.get_quaternion();
            [q.x, q.y, q.z, q.w]
        } else {
            [0.0, 0.0, 0.0, 1.0]
        };

        FerretNetSnapshot {
            pos_m: [pos.x, pos.y, pos.z],
            vel_mps: [vel.x, vel.y, vel.z],
            yaw_rad: st.ferret.yaw,
            flags,
            attack_timer_secs: st.ferret.attack_timer,
            dook_timer_secs: st.ferret.dook_timer,
            fur_wetness: st.ferret.fur_wetness,
            visual_scale,
            ragdoll_rot_quat,
            landmark_id: st.nearest_landmark as u8,
        }
    }

    fn mp_step_physics_outgoing(st: &mut GameState, dt: f32, sprint: bool, jump_held: bool) {
        st.mp_dook_broadcast_timer = (st.mp_dook_broadcast_timer - dt).max(0.0);
        st.mp_last_sprint = sprint;
        st.mp_last_jump_held = jump_held;

        if !st.multiplayer.is_connected_or_hosting() {
            st.chaos.clear_mp_stunts();
            st.ability_vfx.clear_mp_events();
            return;
        }

        Self::mp_flush_ability_events(st);

        st.multiplayer.set_local_landmark(st.nearest_landmark as u8);
        let cur_gear_mask = st.ferret.gear.equipped_mask().words();
        if cur_gear_mask != st.last_synced_gear_mask {
            st.last_synced_gear_mask = cur_gear_mask;
            let appearance = Self::mp_local_appearance(st);
            st.multiplayer.set_local_appearance(appearance);
        }

        let snap = Self::mp_build_local_snapshot(st, sprint, jump_held);
        st.multiplayer.submit_local_snapshot(snap);

        let local_pos = st.ferret.pos();
        let local_vel = if st.ferret.mounted_vehicle_idx.is_some() {
            st.last_rider_vel
        } else {
            st.ferret.live_velocity()
        };
        if let Some((target_id, imp)) = st.remote_ferrets.check_local_tackle(
            local_pos,
            local_vel,
            st.ferret.is_ragdolled(),
            dt,
        ) {
            st.multiplayer
                .send_gameplay_event(GameplayNetEvent::PlayerTackle {
                    target_id,
                    impulse_vel_mps: [imp.x, imp.y, imp.z],
                });
        }

        for (points, label) in st.chaos.drain_mp_stunts() {
            st.multiplayer
                .send_gameplay_event(GameplayNetEvent::ChaosScored { points, label });
        }

        if st.multiplayer.role() == SessionRole::Host {
            st.mp_world_state_accum_secs += dt;
            if st.mp_world_state_accum_secs >= MP_WORLD_STATE_SYNC_INTERVAL_SECS {
                st.mp_world_state_accum_secs = 0.0;
                let world_snap = Self::build_story_world_net_snapshot(st);
                if st.mp_last_world_state_sent != Some(world_snap) {
                    st.mp_last_world_state_sent = Some(world_snap);
                    st.multiplayer.broadcast_world_state(world_snap);
                }
            }

            st.mp_elev_sync_accum_secs += dt;
            st.mp_elev_heartbeat_secs += dt;
            if st.mp_elev_sync_accum_secs >= MP_ELEVATOR_SYNC_INTERVAL_SECS {
                st.mp_elev_sync_accum_secs = 0.0;
                let mut samples = std::mem::take(&mut st.mp_elev_samples_scratch);
                let mut net_states = std::mem::take(&mut st.mp_elev_net_scratch);
                st.elevators.export_net_states(&mut samples);
                net_states.clear();
                for s in &samples {
                    net_states.push(
                        ElevatorNetState {
                            building_idx: s.building_idx,
                            cab_y_m: s.cab_y_m,
                            door_open_frac: s.door_open_frac,
                            target_floor: s.target_floor,
                            phase: s.phase,
                        }
                        .sanitized(),
                    );
                }
                let changed = net_states != st.mp_elev_last_sent;
                if !net_states.is_empty()
                    && (changed || st.mp_elev_heartbeat_secs >= MP_ELEVATOR_HEARTBEAT_SECS)
                {
                    st.mp_elev_heartbeat_secs = 0.0;
                    st.multiplayer.broadcast_elevator_states(&net_states);
                    st.mp_elev_last_sent.clear();
                    st.mp_elev_last_sent.extend_from_slice(&net_states);
                }
                st.mp_elev_samples_scratch = samples;
                st.mp_elev_net_scratch = net_states;
            }
        }
    }

    fn mp_sync_visuals_and_hud(st: &mut GameState, dt_secs: f32, cam_pos: Vector3) {
        if !st.multiplayer.is_connected_or_hosting() {
            if st.remote_ferrets.rig_count() > 0 {
                st.remote_ferrets.clear();
            }
            st.mp_samples_scratch.clear();
            st.mp_hud_friends_scratch.clear();
            st.hud.set_multiplayer_status(false, false, 0, 0, 0, &[]);
            return;
        }

        let mut peer_ids = std::mem::take(&mut st.mp_peer_ids_scratch);
        st.multiplayer.fill_remote_peer_ids(&mut peer_ids);
        let mut samples = std::mem::take(&mut st.mp_samples_scratch);
        samples.clear();
        for &id in &peer_ids {
            if let Some(interp) = st.multiplayer.sample_remote_pose(id, dt_secs) {
                let color_rgb =
                    PLAYER_COLOR_RGB[clamp_color_idx(interp.appearance.color_idx) as usize];
                samples.push(RemoteFerretSample {
                    player_id: interp.player_id,
                    name: interp.appearance.name,
                    color_rgb,
                    equipped_gear: interp.appearance.equipped_gear,
                    pos_m: interp.pos_m,
                    vel_mps: interp.vel_mps,
                    yaw_rad: interp.yaw_rad,
                    flags: interp.flags.0,
                    attack_timer_secs: interp.attack_timer_secs,
                    dook_timer_secs: interp.dook_timer_secs,
                    fur_wetness: interp.fur_wetness,
                    visual_scale: interp.visual_scale,
                    ragdoll_rot_quat: interp.ragdoll_rot_quat,
                });
            }
        }
        st.remote_ferrets.sync_peers(&samples, dt_secs, cam_pos);

        st.mp_hud_dirty_accum_secs += dt_secs;
        if st.mp_hud_dirty_accum_secs >= MP_HUD_SYNC_INTERVAL_SECS {
            st.mp_hud_dirty_accum_secs = 0.0;
            let mut friends = std::mem::take(&mut st.mp_hud_friends_scratch);
            friends.clear();
            for s in samples.iter().take(HUD_MAX_REMOTE_FRIENDS) {
                friends.push(HudRemoteFriend {
                    id: s.player_id,
                    pos: Vector3::new(s.pos_m[0], s.pos_m[1], s.pos_m[2]),
                    color_rgb: s.color_rgb,
                    name: s.name.clone(),
                });
            }
            let is_host = st.multiplayer.role() == SessionRole::Host;
            let player_count = st.multiplayer.peer_count();
            let max_players = usize::from(st.mp_cached_max_players.max(2));
            st.hud.set_multiplayer_status(
                true,
                is_host,
                player_count,
                max_players,
                st.mp_cached_ping_ms,
                &friends,
            );
            st.mp_hud_friends_scratch = friends;
        }

        st.mp_samples_scratch = samples;
        st.mp_peer_ids_scratch = peer_ids;
    }

    fn mp_sync_menu_snapshot(st: &mut GameState, force: bool) {
        let screen = st.menus.screen();
        let mp_open = matches!(screen, crate::game::GameMenuScreen::Multiplayer { .. });
        if st.mp_was_modal_open && !mp_open {
            st.multiplayer.stop_lan_discovery();
        }
        st.mp_was_modal_open = mp_open;
        if !force && !mp_open && !st.multiplayer.is_active() {
            return;
        }
        if !force && (st.mp_clock_secs - st.mp_last_menu_sync_secs) < MP_MENU_SYNC_INTERVAL_SECS {
            return;
        }
        st.mp_last_menu_sync_secs = st.mp_clock_secs;
        let ui = st.multiplayer.build_ui_snapshot();
        st.mp_cached_max_players = ui.max_players.max(2);
        st.mp_cached_ping_ms = ui.ping_ms;
        if !mp_open && !force {
            return;
        }
        let status = match ui.role {
            SessionRole::Offline => MultiplayerSessionStatus::Offline,
            SessionRole::Host => MultiplayerSessionStatus::Host,
            SessionRole::Connecting => MultiplayerSessionStatus::Connecting,
            SessionRole::Client => MultiplayerSessionStatus::Client,
        };
        let roster = ui
            .roster
            .into_iter()
            .map(|r| {
                let landmark_name = LandmarkId::from_index(usize::from(r.landmark_id))
                    .map_or("Island", |lm| lm.spec().short_name);
                MultiplayerRosterEntry {
                    id: r.id,
                    name: r.name,
                    color_idx: r.color_idx,
                    is_local: r.is_local,
                    is_host: r.is_host,
                    ping_ms: r.ping_ms,
                    landmark_name,
                    platform_tag: r.platform_tag,
                }
            })
            .collect();
        let lan_sessions = ui
            .lan_sessions
            .into_iter()
            .map(|l| LanLobbyEntry {
                host_name: l.host_name,
                addr_str: l.addr_str,
                join_code: l.join_code,
                player_count: l.player_count,
                max_players: l.max_players,
                host_game_version: l.host_game_version,
                host_platform: l.host_platform,
                is_compatible: l.is_compatible,
            })
            .collect();
        st.menus.set_multiplayer_snapshot(MultiplayerMenuSnapshot {
            status,
            local_id: ui.local_id,
            local_name: ui.local_name,
            local_color_idx: ui.local_color_idx,
            host_name: ui.host_name,
            bound_port: ui.bound_port,
            lan_addr_str: ui.lan_addr_str,
            join_code: ui.join_code,
            max_players: ui.max_players,
            ping_ms: ui.ping_ms,
            status_text: ui.status_text,
            last_error: ui.last_error,
            game_version: ui.game_version,
            local_platform: ui.local_platform,
            roster,
            lan_sessions,
        });
    }

    fn set_physics_paused(st: &mut GameState, paused: bool) {
        if st.physics_paused != paused {
            st.physics_paused = paused;
            PhysicsServer3D::singleton().set_active(!paused);
        }
    }

    fn build_pause_status_info(st: &GameState) -> PauseStatusInfo {
        PauseStatusInfo {
            landmark_name: st.nearest_landmark.spec().short_name,
            chaos_score: st.chaos.total_score,
            story_phase_label: story_phase_display_label(st.story.state().phase),
            shinies_deposited: st.story.state().shinies_deposited_count(),
            trophies_found: st.activities.trophies_found_count(),
            is_multiplayer: st.multiplayer.is_connected_or_hosting(),
        }
    }

    fn build_save_snapshot(st: &GameState) -> GameSaveData {
        let fpos = st.ferret.pos();
        let active_ability_index = st
            .ferret
            .gear
            .active_ability_gear()
            .map(|kind| kind as u16);
        let mut story = st.story.state().clone();
        story.skip_cinematics = st.settings.skip_cinematics;
        GameSaveData {
            timestamp: current_timestamp_label(),
            play_time_secs: st.play_time_secs.max(0.0).floor() as u64,
            world_secs: st.world_secs,
            player: PlayerSaveData {
                pos_m: [fpos.x, fpos.y, fpos.z],
                ferret_yaw_rad: st.ferret.yaw,
                camera_yaw_rad: st.camera.yaw,
                camera_pitch_rad: st.camera.pitch,
                camera_distance_m: st.camera.distance,
                nearest_landmark: st.nearest_landmark,
            },
            chaos: st.chaos.to_save_data(),
            activities: st.activities.to_save_data(),
            gear: GearSaveData {
                equipped_mask_words: st.ferret.gear.equipped_mask().words(),
                active_ability_index,
            },
            story,
        }
    }

    fn apply_game_settings_live(st: &mut GameState, persist: bool) {
        st.settings.clamp();
        apply_audio_settings_to_server(&st.settings);
        if !st.is_script_run && !Self::is_automated_run(st) {
            apply_display_settings_to_server(&st.settings);
        }
        let quality_tier = st
            .settings
            .graphics_quality
            .resolve(st.input.platform_caps().is_mobile_os);
        let quality_profile = GraphicsQualityProfile::for_tier(quality_tier);
        if let Some(root_n3d) = st
            .ferret
            .body
            .get_parent()
            .and_then(|p| p.try_cast::<Node3D>().ok())
        {
            apply_graphics_quality_profile(
                &root_n3d,
                &mut st.grass_field,
                &mut st.streamer,
                &mut st.camera,
                quality_profile,
                true,
            );
            let root_node: Gd<Node> = root_n3d.upcast();
            apply_ui_scale_to_window(&root_node, st.settings.ui_scale);
        }
        st.ferret
            .rig
            .set_fur_shell_count(quality_profile.fur_shell_count);
        st.camera.set_base_fov_deg(st.settings.base_fov_deg);
        st.camera.set_shake_enabled(st.settings.screen_shake_enabled);
        st.story.set_skip_cinematics(st.settings.skip_cinematics);
        st.camera.set_skip_cinematics(st.settings.skip_cinematics);
        if persist {
            if let Err(err) = save_game_settings_to_user_dir(&st.settings) {
                godot_error!("game_settings save failed: {err}");
            }
            if let Err(err) = st.input.save_config() {
                godot_error!("controls_config save failed: {err}");
            }
        }
        st.hud.mark_dirty();
    }

    fn open_escape_menu(st: &mut GameState) {
        Self::close_all_modals(st);
        st.controls_return_target = None;
        st.save_summaries = list_save_slot_summaries();
        st.menus.open_escape_menu();
        st.hud.set_gameplay_hud_visible(false);
        Self::sync_menu_pause_and_audio(st, true);
        Self::sync_mouse_capture(st, true);
    }

    fn open_main_menu(st: &mut GameState) {
        Self::mp_disconnect(st);
        Self::close_all_modals(st);
        st.controls_return_target = None;
        st.save_summaries = list_save_slot_summaries();
        st.title_orbit_anchor = st.ferret.pos();
        st.pa_system.reset();
        st.hud.set_pa_subtitle_with_tone("", None);
        st.menus.open_main_menu();
        st.hud.set_gameplay_hud_visible(false);
        Self::sync_menu_pause_and_audio(st, true);
        Self::sync_mouse_capture(st, true);
    }

    fn perform_save_to_slot(st: &mut GameState, slot: SaveSlotId) -> Result<(), String> {
        let data = Self::build_save_snapshot(st);
        save_slot_to_user_dir(slot, &data)?;
        st.save_summaries[slot.index()] = SaveSlotSummary::from_save_data(slot, &data, false);
        Ok(())
    }

    fn perform_load_from_slot(st: &mut GameState, slot: SaveSlotId) -> Result<(), String> {
        let (data, warnings) = load_slot_from_user_dir(slot)?;
        for warning in warnings {
            godot_warn!("{}: {warning}", slot.file_path());
        }
        if st.multiplayer.is_active() {
            Self::mp_disconnect(st);
        }
        st.menus.close_all();
        st.controls_return_target = None;
        st.camera.override_pose = None;
        Self::sync_menu_pause_and_audio(st, false);

        Self::reset_transient_gameplay_state(st);
        st.chaos.apply_save_data(&data.chaos);
        st.activities.apply_save_data(&data.activities);
        st.ferret
            .gear
            .restore_from_mask(data.gear.equipped_mask_words, data.gear.active_ability_index);
        st.ferret.refresh_gear_visuals();
        st.ferret.ability_state.reset();
        st.pa_system.reset();

        let mut loaded_story = data.story;
        loaded_story.skip_cinematics = st.settings.skip_cinematics;
        let sync_legacy = !Self::is_automated_run(st) && !st.is_script_run;
        st.story.replace_state(loaded_story, sync_legacy);
        st.camera.set_skip_cinematics(st.settings.skip_cinematics);
        Self::resync_story_world_state(st);
        st.play_time_secs = data.play_time_secs as f64;
        if data.world_secs.is_finite() && data.world_secs > 0.0 {
            st.world_secs = data.world_secs;
        }

        let p = &data.player;
        let raw_pos = Vector3::new(p.pos_m[0], p.pos_m[1], p.pos_m[2]);
        let safe_pos = if st.streamer.is_pos_in_cave_or_interior(raw_pos) {
            raw_pos
        } else {
            let ground_y = st.map.height(p.pos_m[0], p.pos_m[2]);
            let min_y = ground_y.max(world::SEA_LEVEL + 0.8) + 0.25;
            Vector3::new(p.pos_m[0], p.pos_m[1].max(min_y), p.pos_m[2])
        };
        Self::apply_world_teleport(
            st,
            safe_pos,
            p.ferret_yaw_rad,
            p.camera_yaw_rad,
            Some(p.nearest_landmark),
            true,
        );
        st.camera.pitch = p.camera_pitch_rad.clamp(-0.85, 1.15);
        st.camera.distance = p.camera_distance_m.clamp(3.2, 16.0);
        st.prev_chaos_score = st.chaos.total_score;
        st.hud.reset_transient_fx();
        st.hud.set_gameplay_hud_visible(true);
        st.hud.mark_dirty();
        st.prompt_scan_accum_secs = PROMPT_SCAN_INTERVAL_SECS;
        st.activity_journal.refresh(&st.activities, &st.input);
        Self::sync_mouse_capture(st, false);
        if !Self::is_automated_run(st) {
            st.audio.play(SfxKind::ActivityChime, 0.0, -5.0);
        }
        Ok(())
    }

    fn apply_menu_command(st: &mut GameState, cmd: MenuCommand, host: &Gd<Node3D>) {
        match cmd {
            MenuCommand::StartNewGame => {
                if st.multiplayer.is_active() {
                    Self::mp_disconnect(st);
                }
                st.menus.close_all();
                st.controls_return_target = None;
                st.camera.override_pose = None;
                Self::sync_menu_pause_and_audio(st, false);
                Self::reset_transient_gameplay_state(st);
                st.chaos.reset();
                st.activities.reset();
                st.ferret.gear.equip_starter_kit();
                st.ferret.refresh_gear_visuals();
                st.ferret.ability_state.reset();
                st.pa_system.reset();
                st.story.reset_for_new_game(st.settings.skip_cinematics);
                st.camera.set_skip_cinematics(st.settings.skip_cinematics);
                Self::resync_story_world_state(st);
                st.play_time_secs = 0.0;
                Self::teleport_to_landmark(st, LandmarkId::AppleOrchardMarket, false);
                st.prev_chaos_score = st.chaos.total_score;
                st.hud.reset_transient_fx();
                st.hud.set_gameplay_hud_visible(true);
                st.hud.mark_dirty();
                st.prompt_scan_accum_secs = PROMPT_SCAN_INTERVAL_SECS;
                st.activity_journal.refresh(&st.activities, &st.input);
                Self::sync_mouse_capture(st, false);
                if !Self::is_automated_run(st) {
                    st.audio.play(SfxKind::LandmarkFanfare, 0.0, -6.0);
                }
            }
            MenuCommand::ResumeGameplay => {
                st.menus.close_all();
                st.controls_return_target = None;
                st.camera.override_pose = None;
                Self::sync_menu_pause_and_audio(st, false);
                st.hud.set_gameplay_hud_visible(true);
                st.hud.mark_dirty();
                st.prompt_scan_accum_secs = PROMPT_SCAN_INTERVAL_SECS;
                Self::sync_mouse_capture(st, false);
                if !Self::is_automated_run(st) {
                    st.audio.play(SfxKind::ElevatorButton, 0.0, -7.0);
                }
            }
            MenuCommand::SaveToSlot(slot) => match Self::perform_save_to_slot(st, slot) {
                Ok(()) => {
                    st.menus
                        .set_status_message(&format!("Saved to {}!", slot.display_name()));
                    if !Self::is_automated_run(st) {
                        st.audio.play(SfxKind::HoardChime, 0.0, -5.0);
                    }
                }
                Err(err) => {
                    godot_error!("Save failed for {}: {err}", slot.display_name());
                    st.menus.set_status_message("Save failed (see log).");
                }
            },
            MenuCommand::LoadFromSlot(slot) => {
                if let Err(err) = Self::perform_load_from_slot(st, slot) {
                    godot_error!("Load failed for {}: {err}", slot.display_name());
                    st.menus.set_status_message("Load failed (see log).");
                }
            }
            MenuCommand::DeleteSlot(slot) => match delete_slot_in_user_dir(slot) {
                Ok(_) => {
                    st.save_summaries = list_save_slot_summaries();
                    st.menus
                        .set_status_message(&format!("Deleted {}.", slot.display_name()));
                }
                Err(err) => {
                    godot_error!("Delete failed for {}: {err}", slot.display_name());
                    st.menus.set_status_message("Delete failed (see log).");
                }
            },
            MenuCommand::ApplySettings => {
                Self::apply_game_settings_live(st, true);
                st.menus.set_status_message("Settings saved.");
            }
            MenuCommand::ResetSettingsDefaults => {
                st.settings = GameSettings::default();
                Self::apply_game_settings_live(st, true);
                st.menus.set_status_message("Settings reset to defaults.");
            }
            MenuCommand::TestAudioSfx => {
                st.audio.play(SfxKind::Dook, 0.0, -4.0);
                st.menus.set_status_message("Played test sound.");
            }
            MenuCommand::OpenControlsRemapping { return_to } => {
                st.controls_return_target = Some(return_to);
                st.menus.close_all();
                st.controls_menu.set_visible(true, &st.input);
                st.hud.set_gameplay_hud_visible(false);
                Self::sync_menu_pause_and_audio(st, true);
                Self::sync_mouse_capture(st, true);
            }
            MenuCommand::HostMultiplayer {
                port,
                max_players,
                player_name,
                color_idx,
            } => {
                match Self::mp_start_host(st, port, max_players, &player_name, color_idx) {
                    Ok(bound_port) => {
                        st.menus.set_status_message(&format!(
                            "Hosting on UDP {bound_port} • Share code {} or click PLAY!",
                            st.multiplayer.join_code()
                        ));
                        if !Self::is_automated_run(st) {
                            st.audio.play(SfxKind::ActivityChime, 0.0, -5.0);
                        }
                    }
                    Err(err) => {
                        godot_error!("Host multiplayer failed: {err}");
                        st.menus.set_status_message(&format!("Host failed: {err}"));
                    }
                }
                Self::mp_sync_menu_snapshot(st, true);
            }
            MenuCommand::JoinMultiplayer {
                target,
                player_name,
                color_idx,
            } => {
                match Self::mp_start_join(st, &target, &player_name, color_idx) {
                    Ok(()) => {
                        st.menus
                            .set_status_message(&format!("Connecting to {target}..."));
                    }
                    Err(err) => {
                        godot_error!("Join multiplayer failed: {err}");
                        st.menus.set_status_message(&format!("Join failed: {err}"));
                    }
                }
                Self::mp_sync_menu_snapshot(st, true);
            }
            MenuCommand::DisconnectMultiplayer => {
                Self::mp_disconnect(st);
                st.menus.set_status_message("Disconnected from session.");
                Self::mp_sync_menu_snapshot(st, true);
            }
            MenuCommand::TeleportToPeer(peer_id) => {
                if Self::mp_warp_to_peer(st, peer_id) {
                    st.menus.close_all();
                    st.controls_return_target = None;
                    st.camera.override_pose = None;
                    Self::sync_menu_pause_and_audio(st, false);
                    st.hud.set_gameplay_hud_visible(true);
                    Self::sync_mouse_capture(st, false);
                    st.chaos.toast = Some(ToastMessage {
                        title: "WARPED TO FRIEND!".to_string(),
                        subtitle: "Time for co-op mayhem!".to_string(),
                        timer: 2.5,
                        is_celebration: true,
                    });
                    if !Self::is_automated_run(st) {
                        st.audio.play(SfxKind::ActivityChime, 0.12, -5.0);
                    }
                } else {
                    st.menus
                        .set_status_message("Friend position not available yet.");
                }
            }
            MenuCommand::KickPeer(peer_id) => {
                if st.multiplayer.kick_peer(peer_id) {
                    st.menus.set_status_message("Kicked player from session.");
                } else {
                    st.menus.set_status_message("Could not kick player.");
                }
                Self::mp_sync_menu_snapshot(st, true);
            }
            MenuCommand::CopyJoinCode(code) => {
                DisplayServer::singleton().clipboard_set(&code);
                st.menus.set_status_message("Join code copied!");
            }
            MenuCommand::RefreshLanDiscovery => {
                st.multiplayer.refresh_lan_discovery();
                Self::mp_sync_menu_snapshot(st, true);
                st.menus.set_status_message("Scanning LAN for lobbies...");
            }
            MenuCommand::UpdatePlayerProfile { name, color_idx } => {
                st.mp_prefs.player_name = sanitize_player_name(&name);
                st.mp_prefs.color_idx = clamp_color_idx(color_idx);
                Self::mp_save_prefs(st);
                let appearance = Self::mp_local_appearance(st);
                st.multiplayer.set_local_appearance(appearance);
                Self::mp_sync_menu_snapshot(st, true);
            }
            MenuCommand::ReturnToMainMenu => {
                Self::open_main_menu(st);
            }
            MenuCommand::QuitGame => {
                st.debug_quit_requested = true;
                if !st.debug_intercept_quit {
                    PhysicsServer3D::singleton().set_active(true);
                    host.get_tree().quit();
                }
            }
        }
    }

    #[inline]
    fn is_modal_open(st: &GameState) -> bool {
        st.menus.is_open()
            || st.controls_return_target.is_some()
            || st.hud.map_visible
            || st.activity_journal.is_visible()
            || st.wardrobe.is_visible()
            || st.controls_menu.is_visible()
            || st.elevator_picker.is_open()
    }

    fn close_all_modals(st: &mut GameState) {
        if st.hud.map_visible {
            st.hud.set_map_visible(false);
        }
        if st.activity_journal.is_visible() {
            st.activity_journal.set_visible(false);
        }
        if st.wardrobe.is_visible() {
            st.wardrobe.set_visible(false, &st.ferret.gear, &st.input);
        }
        if st.controls_menu.is_visible() {
            st.controls_menu.set_visible(false, &st.input);
        }
        if st.elevator_picker.is_open() {
            st.elevator_picker.close();
            st.active_elevator_picker_idx = None;
        }
        st.input.cancel_capture();
    }

    fn open_elevator_picker(st: &mut GameState, elev_idx: usize) {
        let Some((title, labels, cur_floor, target_floor)) = st.elevators.picker_payload(elev_idx)
        else {
            return;
        };
        let title_owned = title.to_owned();
        let labels_copy: Vec<&'static str> = labels.to_vec();
        Self::close_all_modals(st);
        st.elevator_picker
            .open(&title_owned, &labels_copy, cur_floor, target_floor);
        st.active_elevator_picker_idx = Some(elev_idx);
        st.audio.play(SfxKind::ElevatorButton, 0.0, -7.0);
        Self::sync_mouse_capture(st, true);
        st.hud.mark_dirty();
    }

    fn apply_elevator_picker_action(st: &mut GameState, action: ElevatorPickerAction) {
        match action {
            ElevatorPickerAction::SelectFloor(floor_idx) => {
                if let Some(elev_idx) = st.active_elevator_picker_idx {
                    if st.multiplayer.role() == SessionRole::Client {
                        if let Some(bidx) = st.elevators.building_idx(elev_idx) {
                            st.multiplayer.send_elevator_call(bidx, floor_idx as u8);
                            st.audio.play(SfxKind::ElevatorButton, 0.0, -5.5);
                        }
                    } else if st.elevators.select_floor(elev_idx, floor_idx) {
                        st.audio.play(SfxKind::ElevatorButton, 0.0, -5.5);
                    }
                }
                st.elevator_picker.close();
                st.active_elevator_picker_idx = None;
                Self::sync_mouse_capture(st, false);
                st.hud.mark_dirty();
            }
            ElevatorPickerAction::Close => {
                st.elevator_picker.close();
                st.active_elevator_picker_idx = None;
                Self::sync_mouse_capture(st, false);
                st.hud.mark_dirty();
            }
        }
    }

    fn sync_mouse_capture(st: &mut GameState, modal_open: bool) {
        Self::sync_touch_overlay(st);
        let keep_visible = modal_open
            || st.touch_controls.is_visible()
            || st.input.should_show_touch_controls()
            || st.input.platform_caps().is_mobile_os;
        Input::singleton().set_mouse_mode(if keep_visible {
            MouseMode::VISIBLE
        } else {
            MouseMode::CAPTURED
        });
    }

    fn sync_touch_overlay(st: &mut GameState) {
        let modal_open = Self::is_modal_open(st) || st.input.is_capturing() || Self::is_automated_run(st);
        let should_show = st.input.should_show_touch_controls();
        st.touch_controls
            .sync_visibility(should_show, modal_open, &mut st.input);
        st.hud
            .set_touch_controls_visible(st.touch_controls.is_visible());
        if st.touch_controls.is_visible() || st.input.platform_caps().is_mobile_os {
            Input::singleton().set_mouse_mode(MouseMode::VISIBLE);
        }
    }

    fn drain_input_notices(st: &mut GameState) {
        while let Some(notice) = st.input.take_pending_notice() {
            st.chaos.toast = Some(ToastMessage {
                title: notice.title().to_owned(),
                subtitle: notice.subtitle(),
                timer: 3.4,
                is_celebration: false,
            });
            st.hud.mark_dirty();
        }
    }

    fn set_controls_menu_visible(st: &mut GameState, show: bool) {
        if show {
            Self::close_all_modals(st);
            st.controls_menu.set_visible(true, &st.input);
            Self::sync_menu_pause_and_audio(st, true);
            Self::sync_mouse_capture(st, true);
            st.hud.mark_dirty();
            return;
        }
        st.input.cancel_capture();
        st.controls_menu.set_visible(false, &st.input);
        if let Some(return_to) = st.controls_return_target.take() {
            st.menus.open_settings(return_to);
            st.hud.set_gameplay_hud_visible(false);
            Self::sync_menu_pause_and_audio(st, true);
            Self::sync_mouse_capture(st, true);
            return;
        }
        Self::sync_menu_pause_and_audio(st, false);
        Self::sync_mouse_capture(st, false);
        st.hud.mark_dirty();
    }

    fn apply_journal_action(st: &mut GameState, action: JournalAction) {
        match action {
            JournalAction::Teleport(pos) => {
                st.activity_journal.set_visible(false);
                Self::sync_mouse_capture(st, false);
                Self::teleport_to_world_pos(st, Vector3::new(pos[0], pos[1], pos[2]), false);
            }
            JournalAction::Close => {
                st.activity_journal.set_visible(false);
                Self::sync_mouse_capture(st, false);
            }
        }
    }

    fn apply_controls_menu_action(st: &mut GameState, action: ControlsMenuAction) {
        match action {
            ControlsMenuAction::Close => {
                Self::set_controls_menu_visible(st, false);
            }
            ControlsMenuAction::OpenEscapeMenu => {
                Self::open_escape_menu(st);
            }
            ControlsMenuAction::BeginCapture(target_action, slot) => {
                st.input.begin_capture(target_action, slot);
                let slot_label = match slot {
                    crate::game::input::BindingSlot::KeyboardMouse => "Key / Mouse",
                    crate::game::input::BindingSlot::Gamepad => "Controller button/axis",
                };
                let msg = format!(
                    "Listening for {slot_label} for {}... (Esc to cancel)",
                    target_action.display_name()
                );
                st.controls_menu.set_status_message(&msg);
            }
            ControlsMenuAction::Unbind(target_action, slot) => {
                st.input.profile.unbind(target_action, slot);
                if let Err(err) = st.input.save_config() {
                    godot_error!("controls_config save failed: {err}");
                }
                let msg = if target_action.is_required_nav() {
                    "Pause / Back cannot be unbound.".to_string()
                } else {
                    format!("Unbound {} • Saved!", target_action.display_name())
                };
                st.controls_menu.set_status_message(&msg);
                st.hud.mark_dirty();
            }
            ControlsMenuAction::ResetAction(target_action) => {
                st.input.profile.reset_action(target_action);
                if let Err(err) = st.input.save_config() {
                    godot_error!("controls_config save failed: {err}");
                }
                st.controls_menu.set_status_message(&format!(
                    "Reset {} to default • Saved!",
                    target_action.display_name()
                ));
                st.hud.mark_dirty();
            }
            ControlsMenuAction::ResetAll => {
                st.input.profile.reset_all();
                let default_mode = st.input.touch_controls_mode();
                st.input.set_touch_controls_mode(default_mode);
                if let Err(err) = st.input.save_config() {
                    godot_error!("controls_config save failed: {err}");
                }
                st.controls_menu
                    .set_status_message("All controls reset to defaults • Saved!");
                Self::sync_touch_overlay(st);
                st.hud.mark_dirty();
            }
            ControlsMenuAction::ApplyPreset(preset) => {
                st.input.profile.apply_preset(preset);
                if let Err(err) = st.input.save_config() {
                    godot_error!("controls_config save failed: {err}");
                }
                st.controls_menu.set_status_message(&format!(
                    "Applied {} preset • Saved!",
                    preset.display_name()
                ));
                st.hud.mark_dirty();
            }
            ControlsMenuAction::SettingsChanged => {
                if let Err(err) = st.input.save_config() {
                    godot_error!("controls_config save failed: {err}");
                }
                st.controls_menu
                    .set_status_message("Controller settings saved.");
                Self::sync_touch_overlay(st);
                st.hud.mark_dirty();
            }
        }
    }

    #[inline]
    fn is_automated_run(st: &GameState) -> bool {
        st.smoke_mode
            || st.capture_dir.is_some()
            || st.capture_vehicles_dir.is_some()
            || st.capture_people_dir.is_some()
            || st.capture_people_anim_dir.is_some()
            || st.capture_ferret_dir.is_some()
            || st.capture_bmx_dir.is_some()
            || st.capture_wardrobe_dir.is_some()
            || st.capture_pack4_dir.is_some()
            || st.bench_runner.is_some()
    }

    fn apply_wardrobe_action(st: &mut GameState, action: WardrobeAction) {
        match action {
            WardrobeAction::ToggleEquip(kind) => {
                st.ferret.gear.toggle(kind);
                Self::cancel_unequipped_abilities(st);
                st.ferret.refresh_gear_visuals();
                st.audio.play(SfxKind::Dook, 0.22, -7.0);
                st.activities.on_gear_toggled();
                Self::process_activity_notifications(st);
                st.hud.mark_dirty();
            }
            WardrobeAction::SetActiveAbility(kind) => {
                if st.ferret.gear.set_active_ability(kind) {
                    st.audio.play(SfxKind::ActivityChime, 0.20, -6.0);
                    st.hud.mark_dirty();
                }
            }
            WardrobeAction::EquipStarterKit => {
                st.ferret.gear.equip_starter_kit();
                Self::cancel_unequipped_abilities(st);
                st.ferret.refresh_gear_visuals();
                st.audio.play(SfxKind::ActivityChime, 0.08, -5.0);
                st.activities.on_gear_toggled();
                Self::process_activity_notifications(st);
                st.hud.mark_dirty();
            }
            WardrobeAction::UnequipAll => {
                st.ferret.gear.unequip_all();
                Self::cancel_unequipped_abilities(st);
                st.ferret.refresh_gear_visuals();
                st.audio.play(SfxKind::Dook, -0.15, -7.0);
                st.hud.mark_dirty();
            }
            WardrobeAction::Close => {
                st.wardrobe.set_visible(false, &st.ferret.gear, &st.input);
                Self::sync_mouse_capture(st, false);
                st.hud.mark_dirty();
            }
        }
    }

    fn trigger_gear_ability(
        st: &mut GameState,
        host: &Gd<Node3D>,
    ) -> Option<crate::player::gear::AbilityActivation> {
        let act = gear_actions::trigger_active_ability(
            &mut st.ferret,
            &mut st.props,
            &mut st.npcs,
            &mut st.time_stop_queue,
            &mut st.chaos,
            &mut st.activities,
            &mut st.audio,
            &mut st.camera,
            &mut st.ability_vfx,
            &st.map,
            host,
            st.nearest_landmark,
        );
        if act.is_some() {
            Self::mp_flush_ability_events(st);
            Self::process_activity_notifications(st);
            st.hud.mark_dirty();
        }
        act
    }

    fn detonate_splatiens(st: &mut GameState) -> usize {
        let count = gear_actions::detonate_all_splatiens(
            &mut st.ferret,
            &mut st.props,
            &mut st.npcs,
            &mut st.time_stop_queue,
            &mut st.chaos,
            &mut st.activities,
            &mut st.audio,
            &mut st.camera,
            &mut st.ability_vfx,
            st.nearest_landmark,
        );
        if count > 0 {
            Self::mp_flush_ability_events(st);
            Self::process_activity_notifications(st);
            st.hud.mark_dirty();
        }
        count
    }

    fn process_activity_notifications(st: &mut GameState) {
        if !st.activities.has_notifications() {
            return;
        }
        let quiet = Self::is_automated_run(st);
        let trophies_found = st.activities.trophies_found_count();
        let rings_cleared = st.activities.rings_cleared_count();
        let secrets_discovered = st.activities.secrets_discovered_count();
        let relics_found = st.activities.secret_relics_found_count();
        let mut celebration_burst = false;
        let mut milestone_bonus: u64 = 0;

        for notif in st.activities.drain_notifications() {
            match notif.kind {
                ActivityNotificationKind::TrophyFound => {
                    st.chaos.award_activity_milestone(
                        "GOLDEN FERRET TROPHY!".to_owned(),
                        format!(
                            "{} ({}/{})",
                            notif.title, trophies_found, GOLDEN_TROPHY_COUNT
                        ),
                        notif.title,
                        notif.reward_points,
                    );
                    milestone_bonus = milestone_bonus.saturating_add(notif.reward_points as u64);
                    if !quiet {
                        st.audio.play(SfxKind::ActivityChime, 0.08, -3.0);
                    }
                    celebration_burst = true;
                }
                ActivityNotificationKind::StuntRingCleared => {
                    st.chaos.award_activity_milestone(
                        "STUNT RING CLEARED!".to_owned(),
                        format!("{} ({}/{})", notif.title, rings_cleared, STUNT_RING_COUNT),
                        notif.title,
                        notif.reward_points,
                    );
                    milestone_bonus = milestone_bonus.saturating_add(notif.reward_points as u64);
                    if !quiet {
                        st.audio.play(SfxKind::ActivityChime, 0.22, -3.0);
                    }
                    celebration_burst = true;
                }
                ActivityNotificationKind::ChallengeStarted => {
                    st.chaos.toast = Some(ToastMessage {
                        title: format!("TRIAL STARTED: {}", notif.title),
                        subtitle: notif.subtitle.to_owned(),
                        timer: 3.2,
                        is_celebration: true,
                    });
                    if !quiet {
                        st.audio.play(SfxKind::RaceGate, 0.0, -4.0);
                    }
                }
                ActivityNotificationKind::ChallengeCompleted {
                    medal,
                    improved_medal,
                } => {
                    let title = format!("TRIAL COMPLETE! ({} MEDAL)", medal.short_label());
                    let subtitle = if notif.reward_points > 0 {
                        format!("{} — +{} Chaos!", notif.title, notif.reward_points)
                    } else if improved_medal {
                        format!("{} — New Best Medal!", notif.title)
                    } else {
                        format!("{} — Replayed!", notif.title)
                    };
                    if notif.reward_points > 0 {
                        st.chaos.award_activity_milestone(
                            title,
                            subtitle,
                            notif.title,
                            notif.reward_points,
                        );
                        milestone_bonus =
                            milestone_bonus.saturating_add(notif.reward_points as u64);
                    } else {
                        st.chaos.toast = Some(ToastMessage {
                            title,
                            subtitle,
                            timer: 4.0,
                            is_celebration: true,
                        });
                    }
                    if !quiet {
                        st.audio.play(SfxKind::LandmarkFanfare, 0.06, -3.0);
                    }
                    celebration_burst = true;
                }
                ActivityNotificationKind::ChallengeExpired => {
                    st.chaos.toast = Some(ToastMessage {
                        title: format!("TRIAL EXPIRED: {}", notif.title),
                        subtitle: notif.subtitle.to_owned(),
                        timer: 3.2,
                        is_celebration: false,
                    });
                    if !quiet {
                        st.audio.play(SfxKind::WoodCrash, -0.15, -6.0);
                    }
                }
                ActivityNotificationKind::ChallengeCancelled => {
                    st.chaos.toast = Some(ToastMessage {
                        title: format!("CANCELLED: {}", notif.title),
                        subtitle: notif.subtitle.to_owned(),
                        timer: 2.2,
                        is_celebration: false,
                    });
                    if !quiet {
                        st.audio.play(SfxKind::WoodCrash, -0.22, -8.0);
                    }
                }
                ActivityNotificationKind::RaceStarted => {
                    st.chaos.toast = Some(ToastMessage {
                        title: format!("RACE STARTED: {}", notif.title),
                        subtitle: notif.subtitle.to_owned(),
                        timer: 3.2,
                        is_celebration: true,
                    });
                    if !quiet {
                        st.audio.play(SfxKind::RaceGate, 0.12, -3.5);
                    }
                }
                ActivityNotificationKind::RaceGatePassed {
                    gate_index,
                    total_gates,
                } => {
                    if !quiet {
                        let frac = gate_index as f32 / total_gates.max(1) as f32;
                        st.audio.play(SfxKind::RaceGate, frac * 0.32, -3.5);
                    }
                }
                ActivityNotificationKind::RaceCompleted {
                    medal,
                    elapsed_ms,
                    is_new_best,
                } => {
                    let secs = elapsed_ms as f32 / MS_PER_SEC_F32;
                    let title = format!("RACE FINISH! ({} MEDAL)", medal.short_label());
                    let subtitle = if is_new_best {
                        format!("{} — {secs:.2}s (NEW BEST!)", notif.title)
                    } else {
                        format!("{} — {secs:.2}s", notif.title)
                    };
                    if notif.reward_points > 0 {
                        st.chaos.award_activity_milestone(
                            title,
                            subtitle,
                            notif.title,
                            notif.reward_points,
                        );
                        milestone_bonus =
                            milestone_bonus.saturating_add(notif.reward_points as u64);
                    } else {
                        st.chaos.toast = Some(ToastMessage {
                            title,
                            subtitle,
                            timer: 4.2,
                            is_celebration: true,
                        });
                    }
                    if !quiet {
                        st.audio.play(SfxKind::LandmarkFanfare, 0.10, -2.5);
                    }
                    celebration_burst = true;
                }
                ActivityNotificationKind::RaceExpired => {
                    st.chaos.toast = Some(ToastMessage {
                        title: format!("RACE TIME UP: {}", notif.title),
                        subtitle: notif.subtitle.to_owned(),
                        timer: 3.2,
                        is_celebration: false,
                    });
                    if !quiet {
                        st.audio.play(SfxKind::WoodCrash, -0.15, -6.0);
                    }
                }
                ActivityNotificationKind::RaceCancelled => {
                    st.chaos.toast = Some(ToastMessage {
                        title: format!("RACE CANCELLED: {}", notif.title),
                        subtitle: notif.subtitle.to_owned(),
                        timer: 2.2,
                        is_celebration: false,
                    });
                    if !quiet {
                        st.audio.play(SfxKind::WoodCrash, -0.22, -8.0);
                    }
                }
                ActivityNotificationKind::TaskCompleted { category } => {
                    st.chaos.award_activity_milestone(
                        format!("TASK COMPLETE [{}]: {}", category.short_tag(), notif.title),
                        format!("{} (+{} Chaos)", notif.subtitle, notif.reward_points),
                        notif.title,
                        notif.reward_points,
                    );
                    milestone_bonus = milestone_bonus.saturating_add(notif.reward_points as u64);
                    if !quiet {
                        st.audio.play(SfxKind::ActivityChime, 0.16, -2.5);
                    }
                    celebration_burst = true;
                }
                ActivityNotificationKind::SecretAreaDiscovered { is_cave_system } => {
                    let heading = if is_cave_system {
                        "CAVE SYSTEM DISCOVERED!"
                    } else {
                        "SECRET AREA DISCOVERED!"
                    };
                    st.chaos.award_activity_milestone(
                        heading.to_owned(),
                        format!(
                            "{} ({}/{}) — +{} Chaos!",
                            notif.title, secrets_discovered, SECRET_SITE_COUNT, notif.reward_points
                        ),
                        notif.title,
                        notif.reward_points,
                    );
                    milestone_bonus = milestone_bonus.saturating_add(notif.reward_points as u64);
                    if !quiet {
                        st.audio.play(SfxKind::SecretDiscovery, 0.0, -2.0);
                    }
                    celebration_burst = true;
                }
                ActivityNotificationKind::SecretRelicFound => {
                    st.chaos.award_activity_milestone(
                        "ANCIENT RELIC FOUND!".to_owned(),
                        format!(
                            "{} ({}/{}) — +{} Chaos!",
                            notif.title, relics_found, SECRET_SITE_COUNT, notif.reward_points
                        ),
                        notif.title,
                        notif.reward_points,
                    );
                    milestone_bonus = milestone_bonus.saturating_add(notif.reward_points as u64);
                    if !quiet {
                        st.audio.play(SfxKind::RelicPickup, 0.04, -2.0);
                    }
                    celebration_burst = true;
                }
            }
        }
        st.prev_chaos_score = st.prev_chaos_score.saturating_add(milestone_bonus);

        if celebration_burst {
            let fpos = st.ferret.pos();
            st.ferret.spawn_burst(
                fpos + Vector3::new(0.0, 1.1, 0.0),
                14,
                Color::from_rgb(1.0, 0.88, 0.24),
                6.5,
                0.18,
            );
        }
        st.hud.mark_dirty();
    }

    #[inline]
    fn release_grabbed_npc(st: &mut GameState) -> bool {
        if let Some(id) = st.ferret.detach_grabbed_npc() {
            st.npcs.release_grabbed_npc(id);
            true
        } else {
            false
        }
    }

    #[inline]
    fn clear_grabs(st: &mut GameState) {
        st.ferret.grabbed_prop_idx = None;
        st.ferret.grabbed_prop_rid = None;
        Self::release_grabbed_npc(st);
    }

    #[allow(clippy::too_many_arguments)]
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
        handbrake: bool,
        trick_input: TrickInput,
        host: &Gd<Node3D>,
    ) {
        let total_start = Instant::now();
        let mut timings = SubsystemTimings {
            process_ms: st.last_timings.process_ms,
            ..SubsystemTimings::default()
        };

        // Crisp 2-3 frame micro-hitstop on colossal live impacts (bypassed in deterministic automated/bench runs).
        if !Self::is_automated_run(st) && st.ability_vfx.juice.consume_hitstop(dt) {
            st.ability_vfx.juice.step(dt);
            let fpos = st.ferret.pos();
            Self::update_camera_collision_ray(st, dt, fpos, host);
            timings.total_physics_ms = total_start.elapsed().as_secs_f32() * MS_PER_SEC_F32;
            st.last_timings = timings;
            return;
        }

        // Step elevators on the fixed 60 Hz tick BEFORE ferret locomotion so cab floor motion,
        // hoistway doors, priority floor pins, and rider carrying stay locked in phase.
        let pre_pos = st.ferret.pos();
        let elev_res = st
            .elevators
            .step(dt, pre_pos, st.streamer.building_streamer_mut());
        if elev_res.ding {
            st.audio.play(SfxKind::ElevatorDing, 0.0, -3.5);
        }
        if elev_res.door_sfx {
            st.audio.play(SfxKind::ElevatorDoor, 0.0, -7.0);
        }
        if let Some(ride) = elev_res.active_ride
            && st.ferret.mounted_vehicle_idx.is_none()
        {
            if let Some(rag) = &mut st.ferret.ragdoll {
                let min_y = ride.new_cab_floor_top_y_m + 0.22;
                let max_y = ride.new_cab_floor_top_y_m + ELEVATOR_CAB_CLEAR_H_M - 0.25;
                for rb in [
                    &mut rag.pelvis,
                    &mut rag.chest,
                    &mut rag.head,
                    &mut rag.tail1,
                    &mut rag.tail2,
                ] {
                    if rb.is_instance_valid() && rb.is_inside_tree() {
                        let wp = rb.get_global_position();
                        let lp = ride.building_inv_xform * wp;
                        let ny = (lp.y + ride.dy_m).clamp(min_y, max_y);
                        let nw = ride.building_xform * Vector3::new(lp.x, ny, lp.z);
                        rb.set_global_position(nw);
                    }
                }
            } else if st.ferret.body.is_instance_valid() && st.ferret.body.is_inside_tree() {
                let wp = st.ferret.body.get_global_position();
                let lp = ride.building_inv_xform * wp;
                if should_carry_standing_ferret(
                    lp.y,
                    ride.old_cab_floor_top_y_m,
                    st.ferret.body.is_on_floor(),
                    st.ferret.velocity.y,
                ) {
                    let ny = (lp.y + ride.dy_m).max(ride.new_cab_floor_top_y_m);
                    let nw = ride.building_xform * Vector3::new(lp.x, ny, lp.z);
                    st.ferret.body.set_global_position(nw);
                    if st.ferret.velocity.y < 0.0 {
                        st.ferret.velocity.y = 0.0;
                    }
                }
            }
        }
        if st.elevators.has_moving_cabs() {
            st.elevators.carry_props_in_moving_cabs(&mut st.props);
        }

        // Step ferret movement / ragdoll & record airtime, jump/splash/landing feedback.
        let t0 = Instant::now();
        let pre_pos = st.ferret.pos();
        let water_sample = st.map.water_surface_at(pre_pos.x, pre_pos.z);
        let cam_forward_3d = st.camera.basis_forward_3d();
        let fev = st.ferret.physics_step(
            dt,
            move_world,
            sprint,
            jump_just,
            jump_held,
            crouch,
            water_sample,
            cam_forward_3d,
        );
        if !st.ferret.deferred_prop_pushes.is_empty() {
            let mut pushed_frozen = false;
            for (rid, lin_imp, ang_imp) in st.ferret.deferred_prop_pushes.drain(..) {
                if st.props.queue_prop_impulse_by_rid(
                    rid,
                    lin_imp,
                    ang_imp,
                    &mut st.time_stop_queue,
                ) {
                    pushed_frozen = true;
                }
            }
            if pushed_frozen {
                st.audio.play(SfxKind::TimeStopTick, 0.36, -9.0);
                st.hud.mark_dirty();
            }
        }
        if fev.jumped || fev.air_flipped {
            let pitch = if fev.air_flipped { 0.18 } else { 0.05 };
            st.audio.play(SfxKind::Jump, pitch, -8.0);
        }
        if fev.water_splashed {
            st.audio.play(SfxKind::Splash, 0.08, -6.0);
        }
        if fev.water_dived {
            st.audio.play(SfxKind::WaterDive, 0.0, -5.0);
        }
        if fev.water_breached {
            st.audio.play(SfxKind::WaterBreach, 0.05, -5.5);
        }
        if fev.bubble_pulse {
            st.audio.play(SfxKind::WaterBubble, 0.08, -11.0);
        }
        if fev.swim_stroke_pulse {
            st.audio.play(SfxKind::SwimStroke, 0.0, -12.0);
        }
        if fev.landed_speed_mps > HARD_LANDING_SFX_SPEED_MPS {
            st.audio.play(SfxKind::WoodCrash, -0.30, -10.0);
            let shake =
                ((fev.landed_speed_mps - HARD_LANDING_SFX_SPEED_MPS) * 0.018).clamp(0.06, 0.28);
            st.camera.add_shake(shake);
        }
        let post_step_pos = st.ferret.pos();
        let post_water = st.map.water_surface_at(post_step_pos.x, post_step_pos.z);
        let clear_of_water = post_water.body_kind == WaterBodyKind::None
            || post_step_pos.y > post_water.surface_y_m + AIRTIME_WATER_CLEARANCE_M;
        let is_airborne = if st.ferret.mounted_vehicle_idx.is_some() {
            false
        } else if st.ferret.is_ragdolled() {
            clear_of_water
                && post_step_pos.y
                    > st.map.height(post_step_pos.x, post_step_pos.z) + AIRTIME_RAGDOLL_CLEARANCE_M
        } else {
            !st.ferret.body.is_on_floor() && clear_of_water
        };
        st.camera.set_underwater(st.ferret.is_underwater);
        st.hud.set_water_state(
            st.ferret.in_water,
            st.ferret.is_underwater,
            st.ferret.water_depth_m,
        );
        let pos_changed = st
            .last_shader_ferret_pos
            .is_none_or(|prev| (post_step_pos - prev).length_squared() > FERRET_POS_SHADER_EPS_SQ_M);
        if pos_changed {
            st.last_shader_ferret_pos = Some(post_step_pos);
            RenderingServer::singleton().global_shader_parameter_set(
                &st.shader_globals.ferret_pos,
                &post_step_pos.to_variant(),
            );
        }
        if is_airborne {
            st.activities.on_air_time(dt);
        }
        // Step active wearable cooldowns, sustained 60 Hz ability fields, projectiles, and pooled world VFX at full `dt`.
        gear_actions::step_active_abilities(
            dt,
            &mut st.ferret,
            &mut st.props,
            &mut st.npcs,
            &mut st.time_stop_queue,
            &mut st.chaos,
            &mut st.activities,
            &mut st.audio,
            &mut st.camera,
            &mut st.ability_vfx,
            &st.map,
            host,
            st.nearest_landmark,
        );
        timings.ferret_ms = t0.elapsed().as_secs_f32() * MS_PER_SEC_F32;

        // Dilate external world subsystems (`vehicles`, `props`, `npcs`, `activities`) while ferret stays 1.0x!
        let world_scale = combine_world_time_scales(
            st.ferret.ability_state.world_time_scale(),
            st.camera.director_story_time_scale(),
        );
        let world_dt = dt * world_scale;

        // Step vehicles, seat rider if mounted, track vehicle distance, and apply ram/crash/trick feedback.
        let t0 = Instant::now();
        st.vehicle_ram_cooldown_secs = (st.vehicle_ram_cooldown_secs - dt).max(0.0);
        let veh_res: VehicleStepResult =
            if world_dt > 0.0 || st.ferret.mounted_vehicle_idx.is_some() {
                st.vehicles.update(
                    dt,
                    world_dt,
                    &st.map,
                    post_step_pos,
                    st.ferret.mounted_vehicle_idx,
                    throttle,
                    steer,
                    handbrake,
                    trick_input,
                    st.npcs.active_pedestrian_positions(),
                    host,
                )
            } else {
                VehicleStepResult::default()
            };
        st.last_rider_vel = veh_res.rider_vel;
        st.last_mounted_is_trick_ride = veh_res.mounted_is_trick_ride;
        st.last_trick_in_air = veh_res.trick_in_air;
        st.last_trick_combo_count = veh_res.trick_combo_count;
        st.last_trick_hint = veh_res.live_trick_hint;
        if let Some(rp) = veh_res.rider_pose {
            st.ferret.apply_mounted_frame(
                dt,
                rp.world_pos,
                rp.euler_yxz,
                veh_res.rider_vel,
                rp.mount_input,
            );
            if veh_res.trick_in_air {
                st.activities.on_air_time(dt);
            }
            if let Some(prev) = st.prev_vehicle_pos {
                let step_dist_m = (rp.world_pos - prev).length();
                if step_dist_m > 0.001 && step_dist_m < MAX_VEHICLE_STEP_DIST_M {
                    st.activities.on_vehicle_distance(step_dist_m);
                }
            }
            st.prev_vehicle_pos = Some(rp.world_pos);
        } else {
            st.prev_vehicle_pos = None;
        }
        if veh_res.trick_jumped {
            let fpos_now = st.ferret.pos();
            st.audio.play(SfxKind::Jump, 0.14, -7.0);
            st.ferret.spawn_burst(
                fpos_now - Vector3::new(0.0, 0.12, 0.0),
                6,
                Color::from_rgb(0.90, 0.86, 0.74),
                3.8,
                0.12,
            );
        }
        if veh_res.trick_triggered.is_some() {
            let fpos_now = st.ferret.pos();
            st.audio.play(SfxKind::RaceGate, 0.22, -6.0);
            st.ferret.spawn_burst(
                fpos_now + Vector3::new(0.0, 0.30, 0.0),
                8,
                Color::from_rgb(0.45, 0.96, 1.0),
                5.2,
                0.12,
            );
        }
        if let Some(combo) = veh_res.stomped_combo {
            let fpos_now = st.ferret.pos();
            st.chaos
                .award_stunt(&combo.label, combo.points, Some(st.nearest_landmark));
            st.audio.play(SfxKind::ActivityChime, 0.18, -3.0);
            st.camera.add_shake(0.14);
            st.ferret.spawn_burst(
                fpos_now + Vector3::new(0.0, 0.25, 0.0),
                14,
                Color::from_rgb(1.0, 0.88, 0.24),
                6.4,
                0.16,
            );
        }
        if let Some(bail) = veh_res.trick_bail {
            let fpos_now = st.ferret.pos();
            Self::enter_ragdoll_clean(
                st,
                Vector3::new(bail.launch_vel[0], bail.launch_vel[1], bail.launch_vel[2]),
            );
            st.chaos
                .award_stunt(bail.label, 25, Some(st.nearest_landmark));
            st.audio.play(SfxKind::WoodCrash, -0.04, -3.5);
            st.audio.play(SfxKind::NpcYelp, 0.28, -5.0);
            st.camera.add_shake(0.38);
            st.ferret.spawn_burst(
                fpos_now + Vector3::new(0.0, 0.45, 0.0),
                12,
                Color::from_rgb(1.0, 0.72, 0.25),
                6.5,
                0.14,
            );
        }
        if let Some((crash_pos, impact_speed)) = veh_res.wall_crash {
            st.audio.play(SfxKind::WoodCrash, -0.06, -3.5);
            let shake = (impact_speed * WALL_CRASH_SHAKE_SCALE)
                .clamp(WALL_CRASH_SHAKE_MIN, WALL_CRASH_SHAKE_MAX);
            st.camera.add_shake(shake);
            st.ferret.spawn_burst(
                crash_pos + Vector3::new(0.0, 0.35, 0.0),
                12,
                Color::from_rgb(1.0, 0.82, 0.32),
                7.0,
                0.14,
            );
        }
        if let Some((ram_pos, speed)) = veh_res.ram_hit {
            if st.vehicle_ram_cooldown_secs <= 0.0 {
                let ram_power = (speed * 1.15).clamp(8.0, 32.0);
                let p_hits = st.props.apply_radial_impulse_with_freeze(
                    ram_pos,
                    VEHICLE_RAM_RADIUS_M,
                    ram_power,
                    &mut st.time_stop_queue,
                );
                let n_hits = st.npcs.trigger_ragdoll_in_radius_with_freeze(
                    ram_pos,
                    VEHICLE_RAM_RADIUS_M,
                    ram_power,
                    &mut st.time_stop_queue,
                );
                if p_hits > 0 || !n_hits.is_empty() {
                    Self::mp_broadcast_radial_impulse(st, ram_pos, VEHICLE_RAM_RADIUS_M, ram_power);
                    st.vehicle_ram_cooldown_secs = VEHICLE_RAM_COOLDOWN_SECS;
                    let mut played_chicken = false;
                    let mut played_yelp = false;
                    for (lm_opt, is_chicken) in &n_hits {
                        let pts = if *is_chicken { 160 } else { 220 };
                        st.chaos.award_ragdoll("ROAD RAGE!", pts, *lm_opt);
                        if *is_chicken && !played_chicken {
                            played_chicken = true;
                            st.audio.play(SfxKind::ChickenCluck, 0.08, -4.0);
                        } else if !*is_chicken && !played_yelp {
                            played_yelp = true;
                            st.audio.play(SfxKind::NpcYelp, 0.08, -4.0);
                        }
                    }
                    if !n_hits.is_empty() {
                        st.activities.on_ragdoll(n_hits.len() as u32);
                    }
                    if p_hits > 0 {
                        let pts = 90 * p_hits as u32;
                        st.chaos
                            .award_stunt("VEHICLE RAM!", pts, Some(st.nearest_landmark));
                        st.activities.on_prop_impact(p_hits as u32);
                    }
                    st.audio.play(SfxKind::WoodCrash, 0.06, -4.0);
                    st.camera.add_shake(0.32);
                    st.ferret.spawn_burst(
                        ram_pos + Vector3::new(0.0, 0.6, 0.0),
                        10,
                        Color::from_rgb(1.0, 0.78, 0.25),
                        6.0,
                        0.12,
                    );
                }
            }
        }
        timings.vehicles_ms = t0.elapsed().as_secs_f32() * MS_PER_SEC_F32;

        let fpos = st.ferret.pos();
        let fpos_arr = [fpos.x, fpos.y, fpos.z];

        // High-speed ferret tackle & flying-ragdoll bowling!
        st.tackle_cooldown_secs = (st.tackle_cooldown_secs - dt).max(0.0);
        let ferret_ragdoll_speed = if st.ferret.is_ragdolled() {
            st.ferret.ragdoll_speed_mps()
        } else {
            0.0
        };
        let ferret_horiz_speed =
            Vector3::new(st.ferret.velocity.x, 0.0, st.ferret.velocity.z).length();
        if st.ferret.mounted_vehicle_idx.is_none() && st.tackle_cooldown_secs <= 0.0 {
            let is_ragdoll_bowl =
                st.ferret.is_ragdolled() && ferret_ragdoll_speed > TACKLE_RAGDOLL_SPEED_MPS;
            let is_sprint_tackle =
                !st.ferret.is_ragdolled() && ferret_horiz_speed > TACKLE_SPRINT_SPEED_MPS;
            if is_ragdoll_bowl || is_sprint_tackle {
                let impact_speed = if is_ragdoll_bowl {
                    ferret_ragdoll_speed
                } else {
                    ferret_horiz_speed
                };
                let power = (impact_speed * 1.1).clamp(10.0, 28.0);
                let p_hits = if is_ragdoll_bowl {
                    st.props.apply_radial_impulse_with_freeze(
                        fpos,
                        TACKLE_RADIUS_M,
                        power,
                        &mut st.time_stop_queue,
                    )
                } else {
                    0
                };
                let n_hits = st.npcs.trigger_ragdoll_in_radius_with_freeze(
                    fpos,
                    TACKLE_RADIUS_M,
                    power,
                    &mut st.time_stop_queue,
                );
                if p_hits > 0 || !n_hits.is_empty() {
                    if is_ragdoll_bowl {
                        Self::mp_broadcast_radial_impulse(st, fpos, TACKLE_RADIUS_M, power);
                    }
                    st.tackle_cooldown_secs = TACKLE_COOLDOWN_SECS;
                    let label = if is_ragdoll_bowl {
                        "FERRET BOWLING!"
                    } else {
                        "FERRET TACKLE!"
                    };
                    let mut played_chicken = false;
                    let mut played_yelp = false;
                    for (lm_opt, is_chicken) in &n_hits {
                        let pts = if *is_chicken { 150 } else { 210 };
                        st.chaos.award_ragdoll(label, pts, *lm_opt);
                        if *is_chicken && !played_chicken {
                            played_chicken = true;
                            st.audio.play(SfxKind::ChickenCluck, 0.10, -4.5);
                        } else if !*is_chicken && !played_yelp {
                            played_yelp = true;
                            st.audio.play(SfxKind::NpcYelp, 0.10, -4.5);
                        }
                    }
                    if !n_hits.is_empty() {
                        st.activities.on_ragdoll(n_hits.len() as u32);
                    }
                    if p_hits > 0 {
                        st.chaos
                            .award_stunt(label, 80 * p_hits as u32, Some(st.nearest_landmark));
                        st.activities.on_prop_impact(p_hits as u32);
                        st.audio.play(SfxKind::WoodCrash, 0.08, -5.0);
                    }
                    st.camera.add_shake(0.24);
                    st.ferret.spawn_burst(
                        fpos + Vector3::new(0.0, 0.6, 0.0),
                        10,
                        Color::from_rgb(1.0, 0.85, 0.30),
                        6.0,
                        0.12,
                    );
                }
            }
        }

        // Check collectibles (Golden Ferret Trophies & aerial Stunt Rings), Sprint Race gates, and active timers.
        if st.activities.check_trophy_pickup(fpos_arr).is_some() {
            st.ferret.spawn_burst(
                fpos + Vector3::new(0.0, 0.9, 0.0),
                14,
                Color::from_rgb(1.0, 0.88, 0.22),
                6.0,
                0.16,
            );
        }
        st.activities.check_secret_discovery(fpos_arr);
        if let Some((relic_site, _)) = st.activities.check_secret_relic_pickup(fpos_arr) {
            st.streamer.hide_secret_relic(relic_site);
            st.story.on_secret_relic_collected(relic_site);
            st.ferret.spawn_burst(
                fpos + Vector3::new(0.0, 1.0, 0.0),
                18,
                Color::from_rgb(0.84, 0.56, 1.0),
                6.8,
                0.18,
            );
        }
        if st.activities.check_ring_pass(fpos_arr).is_some() {
            st.ferret.spawn_burst(
                fpos + Vector3::new(0.0, 0.6, 0.0),
                12,
                Color::from_rgb(0.45, 0.95, 1.0),
                6.5,
                0.16,
            );
        }
        if st.activities.check_race_gate(fpos_arr).is_some() {
            st.ferret.spawn_burst(
                fpos + Vector3::new(0.0, 0.8, 0.0),
                10,
                Color::from_rgb(0.25, 0.96, 0.72),
                5.5,
                0.14,
            );
        }
        st.activities.update(world_dt);

        // Keep grabbed prop or ragdolled NPC tethered, check passive gags, and step physics props.
        let t0 = Instant::now();
        let prop_anchor =
            fpos + st.ferret.forward() * PROP_CARRY_FWD_M + Vector3::new(0.0, PROP_CARRY_UP_M, 0.0);
        if let Some(pidx) = st.ferret.grabbed_prop_idx {
            match st.props.pull_grabbed_prop(pidx, prop_anchor) {
                PropTetherResult::Held => {}
                PropTetherResult::Snapped => {
                    st.ferret.grabbed_prop_idx = None;
                    st.ferret.grabbed_prop_rid = None;
                }
                PropTetherResult::Hoarded(lm, item_label) => {
                    st.ferret.grabbed_prop_idx = None;
                    st.ferret.grabbed_prop_rid = None;
                    st.chaos.record_hoard(lm, item_label);
                    st.activities.on_hoard_delivery();
                    st.story.on_hoard_delivery(lm, item_label);
                    st.audio.play(SfxKind::HoardChime, 0.0, -3.0);
                    st.ferret.spawn_burst(
                        fpos + Vector3::new(0.0, 0.8, 0.0),
                        12,
                        Color::from_rgb(1.0, 0.86, 0.22),
                        5.0,
                        0.14,
                    );
                }
            }
        } else if let Some(nid) = st.ferret.grabbed_npc_id {
            let drag_anchor = st.ferret.bite_drag_anchor();
            let drag_vel = st.ferret.live_velocity();
            if !st.npcs.pull_grabbed_npc(nid, drag_anchor, drag_vel) {
                st.ferret.detach_grabbed_npc();
            }
        }

        // Check passive bounce/geyser/pinball bumper triggers for BOTH standing AND ragdolled ferrets!
        st.ferret_gag_cooldown_secs = (st.ferret_gag_cooldown_secs - dt).max(0.0);
        if st.ferret.mounted_vehicle_idx.is_none() && st.ferret_gag_cooldown_secs <= 0.0 {
            for g in &st.props.gags {
                if (fpos - g.pos).length_squared() <= g.radius * g.radius
                    && matches!(
                        g.kind,
                        GagKind::Trampoline | GagKind::Geyser | GagKind::PinballBumper
                    )
                {
                    let launch_vel = if g.kind == GagKind::PinballBumper {
                        let mut horiz = fpos - g.pos;
                        horiz.y = 0.0;
                        let dir = if horiz.length_squared() > 1e-4 {
                            horiz.normalized()
                        } else {
                            Vector3::new(g.dir.x, 0.0, g.dir.z).normalized_or_zero()
                        };
                        dir * g.power + Vector3::new(0.0, g.power * 0.55, 0.0)
                    } else {
                        g.dir * g.power + Vector3::new(0.0, g.power * 0.45, 0.0)
                    };
                    st.ferret.on_gag_launch(launch_vel);
                    st.ferret_gag_cooldown_secs = FERRET_GAG_COOLDOWN_SECS;
                    st.audio.play(
                        if g.kind == GagKind::Geyser {
                            SfxKind::Splash
                        } else {
                            SfxKind::Jump
                        },
                        0.12,
                        -4.0,
                    );
                    st.camera.add_shake(0.35);
                    st.chaos.award_stunt(g.label, 120, Some(g.landmark));
                    st.activities.on_gag_triggered();
                    st.story.on_gag_completed(g.landmark, g.kind);
                    st.ferret
                        .spawn_burst(fpos, 8, Color::from_rgb(0.68, 0.94, 1.0), 5.5, 0.16);
                    break;
                }
            }
            if st.ferret_gag_cooldown_secs <= 0.0 {
                'cave_gags: for gags in st.active_cave_gags.values() {
                    for g in gags {
                        let gpos = Vector3::new(g.pos[0], g.pos[1], g.pos[2]);
                        if (fpos - gpos).length_squared() <= g.radius_m * g.radius_m {
                            let gdir = Vector3::new(g.dir[0], g.dir[1], g.dir[2]);
                            let launch_vel =
                                gdir * g.power + Vector3::new(0.0, g.power * 0.45, 0.0);
                            st.ferret.on_gag_launch(launch_vel);
                            st.ferret_gag_cooldown_secs = FERRET_GAG_COOLDOWN_SECS;
                            st.audio.play(
                                match g.kind {
                                    CaveGagKind::Geyser => SfxKind::Splash,
                                    CaveGagKind::BounceMushroom => SfxKind::Jump,
                                },
                                0.14,
                                -4.0,
                            );
                            st.camera.add_shake(0.32);
                            st.chaos.award_stunt(g.label, 120, None);
                            st.activities.on_gag_triggered();
                            st.ferret.spawn_burst(
                                fpos,
                                10,
                                match g.kind {
                                    CaveGagKind::Geyser => Color::from_rgb(0.45, 0.92, 1.0),
                                    CaveGagKind::BounceMushroom => Color::from_rgb(0.84, 0.56, 1.0),
                                },
                                5.8,
                                0.16,
                            );
                            break 'cave_gags;
                        }
                    }
                }
            }
        }
        // Step physics props & score impacts (skipped cleanly when world_dt == 0.0 during Time Stop).
        if world_dt > 0.0 {
            st.props.step_gag_launches();
            let mut impact_count = 0_u32;
            let mut any_glass = false;
            let mut any_wood = false;
            for ev in st.props.update(world_dt) {
                st.chaos.award_stunt(ev.stunt, ev.points, Some(ev.landmark));
                impact_count = impact_count.saturating_add(1);
                if ev.is_glass {
                    any_glass = true;
                } else {
                    any_wood = true;
                }
            }
            if any_glass {
                st.audio.play(SfxKind::GlassShatter, 0.08, -7.0);
            }
            if any_wood {
                st.audio.play(SfxKind::WoodCrash, 0.08, -7.0);
            }
            if impact_count > 0 {
                let agg_shake = (0.18 + (impact_count.saturating_sub(1) as f32) * 0.04).min(0.38);
                st.camera.add_shake(agg_shake);
                st.activities.on_prop_impact(impact_count);
            }
        }
        timings.props_ms = t0.elapsed().as_secs_f32() * MS_PER_SEC_F32;

        // Step NPCs and bounce active NPC ragdolls off passive gags (skipped cleanly during Time Stop).
        let t0 = Instant::now();
        if world_dt > 0.0 {
            st.npcs.step_gag_launches(&st.props.gags);
            st.npcs.update(
                world_dt,
                &st.map,
                fpos,
                st.vehicles.traffic_hazard_positions(),
            );
        }
        let ep1_completed = st.story.state().episodes_completed[EpisodeId::Ep1.index()];
        let dog_gate_open = st.story.is_ep1_dog_gate_open();
        let dog_target = if dog_gate_open || ep1_completed {
            st.ep1_lookout_points.ranger_pos
        } else {
            st.ep1_lookout_points.dog_start_pos
        };
        st.stray_dog
            .update_grounded(world_dt, dog_target, &st.map);
        if dog_gate_open
            && !ep1_completed
            && let Some(dog_node) = &st.stray_dog_node
            && dog_node.is_instance_valid()
        {
            let dog_pos = dog_node.get_position();
            let dx = dog_pos.x - st.ep1_lookout_points.ranger_pos.x;
            let dz = dog_pos.z - st.ep1_lookout_points.ranger_pos.z;
            if dx * dx + dz * dz <= DOG_REUNION_TRIGGER_RADIUS_SQ_M {
                st.story.on_dog_reunion_reached();
            }
        }
        let museum_local = world_to_museum_local(&st.ep3_museum_points, fpos);
        let in_museum_vent = point_in_aabb(
            museum_local,
            MUSEUM_VENT_AABS_LOCAL_M[0].0,
            MUSEUM_VENT_AABS_LOCAL_M[0].1,
        ) || point_in_aabb(
            museum_local,
            MUSEUM_VENT_AABS_LOCAL_M[1].0,
            MUSEUM_VENT_AABS_LOCAL_M[1].1,
        );
        let lighthouse_local = world_to_landmark_local(
            st.ep4_mega_points.lighthouse_origin,
            st.ep4_mega_points.lighthouse_yaw,
            fpos,
        );
        let in_lighthouse_vent = point_in_aabb(
            lighthouse_local,
            LIGHTHOUSE_VENT_AABS_LOCAL_M[0].0,
            LIGHTHOUSE_VENT_AABS_LOCAL_M[0].1,
        ) || point_in_aabb(
            lighthouse_local,
            LIGHTHOUSE_VENT_AABS_LOCAL_M[1].0,
            LIGHTHOUSE_VENT_AABS_LOCAL_M[1].1,
        );
        let dome_pts = *st.climax_dome.world_points();
        let dome_local = world_to_landmark_local(dome_pts.dome_origin, dome_pts.dome_yaw, fpos);
        let in_dome_vent = point_in_aabb(
            dome_local,
            DOME_VENT_AABS_LOCAL_M[0].0,
            DOME_VENT_AABS_LOCAL_M[0].1,
        ) || point_in_aabb(
            dome_local,
            DOME_VENT_AABS_LOCAL_M[1].0,
            DOME_VENT_AABS_LOCAL_M[1].1,
        );
        let in_any_vent = in_museum_vent || in_lighthouse_vent || in_dome_vent;
        st.ferret.set_in_vent(in_any_vent);
        if in_museum_vent && !st.was_in_museum_vent {
            st.story.on_vent_entered();
        }
        if in_dome_vent
            && !st.was_in_dome_vent
            && matches!(
                st.story.state().phase,
                StoryPhase::PreClimaxReveal | StoryPhase::Climax(_)
            )
        {
            st.story.on_climax_vent_entered();
        }
        if (!in_museum_vent && st.was_in_museum_vent)
            || (!in_lighthouse_vent && st.was_in_lighthouse_vent)
            || (!in_dome_vent && st.was_in_dome_vent)
        {
            st.ferret.trigger_story_anim(FerretStoryAnim::SootShake);
        }
        st.was_in_museum_vent = in_museum_vent;
        st.was_in_lighthouse_vent = in_lighthouse_vent;
        st.was_in_dome_vent = in_dome_vent;

        let ferret_speed = st.ferret.live_velocity().length();
        match st.story.state().phase {
            StoryPhase::Climax(ClimaxBeat::Beat1) => {
                let rx = dome_local[0] - DOME_RING_ENTRY_LOCAL_M[0];
                let rz = dome_local[2] - DOME_RING_ENTRY_LOCAL_M[2];
                if !in_dome_vent && rx * rx + rz * rz <= DOME_VENT_EXIT_RING_RADIUS_SQ_M {
                    st.story.on_climax_ring_entered();
                }
            }
            StoryPhase::Climax(ClimaxBeat::Beat2) => {
                let gx = fpos.x - dome_pts.vent_dump_pos.x;
                let gz = fpos.z - dome_pts.vent_dump_pos.z;
                if gx * gx + gz * gz <= DOME_GRATE_TRIGGER_RADIUS_SQ_M
                    && fpos.y >= dome_pts.floor_y_m + DOME_GRATE_TRIGGER_MIN_HEIGHT_M
                {
                    st.story.on_climax_vent_dumped();
                }
            }
            StoryPhase::Climax(ClimaxBeat::Beat3) => {
                let dx = fpos.x - dome_pts.desk_pos.x;
                let dz = fpos.z - dome_pts.desk_pos.z;
                if dx * dx + dz * dz <= DOME_DESK_TRIGGER_RADIUS_SQ_M {
                    st.story.on_climax_drawer_bumped();
                }
            }
            StoryPhase::Climax(ClimaxBeat::Beat4) => {
                let lx = fpos.x - dome_pts.ramp_pos.x;
                let lz = fpos.z - dome_pts.ramp_pos.z;
                if lx * lx + lz * lz <= DOME_RAMP_TRIGGER_RADIUS_SQ_M
                    && ferret_speed >= DOME_RAMP_MIN_SPEED_MPS
                {
                    st.story.on_climax_ramp_launched();
                }
            }
            StoryPhase::Climax(ClimaxBeat::Beat5) => {
                let cx = fpos.x - dome_pts.console_pos.x;
                let cz = fpos.z - dome_pts.console_pos.z;
                let dist_sq = cx * cx + cz * cz;
                if dist_sq <= DOME_CONSOLE_HIT_RADIUS_SQ_M
                    && ferret_speed >= DOME_CONSOLE_MIN_SPEED_MPS
                {
                    st.story.on_climax_console_shattered();
                } else if dist_sq <= DOME_HANG_SPHERE_RADIUS_SQ_M
                    && fpos.y > dome_pts.floor_y_m + DOME_HANG_MIN_HEIGHT_M
                {
                    st.story.on_climax_hang_entered();
                }
            }
            StoryPhase::Climax(ClimaxBeat::Beat6) => {
                if st.beat6_active && !Self::is_automated_run(st) {
                    if st.camera.director_mode() == DirectorMode::ClimaxBulletTimeOrbit {
                        st.beat6_orbit_entered = true;
                    } else if st.beat6_orbit_entered && !st.story.is_climax_console_shattered() {
                        st.story.on_climax_console_shattered();
                    }
                }
                let cx = fpos.x - dome_pts.console_pos.x;
                let cz = fpos.z - dome_pts.console_pos.z;
                if !st.story.is_climax_console_shattered()
                    && cx * cx + cz * cz <= DOME_CONSOLE_HIT_RADIUS_SQ_M
                    && ferret_speed >= DOME_CONSOLE_MIN_SPEED_MPS
                {
                    st.story.on_climax_console_shattered();
                }
            }
            _ => {}
        }
        let nose_sock = st.ferret.nose_socket();
        let nose_world_pos = if nose_sock.is_instance_valid() && nose_sock.is_inside_tree() {
            nose_sock.get_global_position()
        } else {
            fpos + Vector3::new(0.0, 0.35, 0.0)
        };
        st.climax_dome.step(dt, nose_world_pos);
        st.main_hoard_den.step(dt);

        if !st.story.is_ep4_turnstile_jammed() || !st.story.is_ep4_rail_derailed() {
            let grabbing =
                st.ferret.grabbed_prop_idx.is_some() || st.ferret.grabbed_npc_id.is_some();
            if !st.story.is_ep4_turnstile_jammed() && ferret_speed > EP4_TURNSTILE_TRIGGER_SPEED_MPS
            {
                let tp = st.ep4_mega_points.turnstile_pos;
                let dx = fpos.x - tp.x;
                let dy = fpos.y - tp.y;
                let dz = fpos.z - tp.z;
                if dx * dx + dy * dy + dz * dz < EP4_TURNSTILE_TRIGGER_DIST_SQ_M {
                    st.story.on_turnstile_jammed();
                }
            }
            if !st.story.is_ep4_rail_derailed()
                && (ferret_speed > EP4_SWITCH_TRIGGER_SPEED_MPS || grabbing)
            {
                for sp in &st.ep4_mega_points.station_switch_positions {
                    let dx = fpos.x - sp.x;
                    let dy = fpos.y - sp.y;
                    let dz = fpos.z - sp.z;
                    if dx * dx + dy * dy + dz * dz < EP4_SWITCH_TRIGGER_DIST_SQ_M {
                        st.story.on_rail_derailed();
                        break;
                    }
                }
            }
        }
        Self::sync_story_bots(st, fpos);
        if let Some(nudge) = st
            .cleaning_bots
            .update(world_dt, fpos, st.ferret.live_velocity())
        {
            if st.ferret.is_ragdolled() {
                st.ferret.apply_ragdoll_launch(nudge);
            } else if st.ferret.mounted_vehicle_idx.is_none() {
                let next_vel = Vector3::new(nudge.x, st.ferret.velocity.y.max(nudge.y), nudge.z);
                st.ferret.velocity = next_vel;
                st.ferret.body.set_velocity(next_vel);
            }
        }
        timings.npcs_ms = t0.elapsed().as_secs_f32() * MS_PER_SEC_F32;

        // Toggle static Hero Chaos Zone gameplay & interior lighting dynamically.
        let t0 = Instant::now();
        let sev = st.streamer.update(fpos, false);
        Self::apply_stream_event(st, sev);
        st.ambient_stream_accum_secs += dt;
        if st.ambient_stream_accum_secs >= AMBIENT_STREAM_INTERVAL_SECS {
            st.ambient_stream_accum_secs = 0.0;
            st.npcs.update_ambient_streaming(fpos);
        }
        timings.stream_ms = t0.elapsed().as_secs_f32() * MS_PER_SEC_F32;

        // Update nearest landmark discovery & honest active banner (using live mounted poses).
        let hud_t0 = Instant::now();
        let mut best_lm = st.nearest_landmark;
        let mut best_d_sq = f32::MAX;
        for spec in LANDMARKS.iter() {
            let (lm_pos, _) = st.streamer.landmark_world_pose(spec.id);
            let dx = fpos.x - lm_pos.x;
            let dz = fpos.z - lm_pos.z;
            let d_sq = dx * dx + dz * dz;
            if d_sq < best_d_sq {
                best_d_sq = d_sq;
                best_lm = spec.id;
            }
        }
        if best_d_sq < LANDMARK_DISCOVER_RADIUS_SQ_M && st.chaos.visit_landmark(best_lm) {
            st.activities.on_landmark_discovered();
            if !Self::is_automated_run(st) {
                st.audio.play(SfxKind::LandmarkFanfare, 0.0, -5.0);
            }
        }
        let best_d = best_d_sq.sqrt();
        let district = st.map.district_at(fpos.x, fpos.z);
        st.nearest_landmark = best_lm;
        st.nearest_dist_m = best_d;
        st.active_landmark = if (best_d <= LANDMARK_BANNER_RADIUS_M
            && best_lm.spec().district == district)
            || best_d <= LANDMARK_BANNER_OVERRIDE_RADIUS_M
        {
            Some(best_lm)
        } else {
            None
        };
        let is_auto = Self::is_automated_run(st);
        let fpos_arr = [fpos.x, fpos.y, fpos.z];
        st.story.step(dt, fpos_arr, is_auto);
        Self::process_story_events(st, fpos_arr, is_auto);
        let story_moods = st.story.biome_moods();
        st.npcs.set_biome_moods(story_moods);
        st.story_overlay.apply_biome_moods(story_moods);
        Self::sync_story_shader_globals(st);
        st.pa_system.update(dt, fpos_arr, st.story.active_pa_line());
        st.music.update(
            dt,
            st.story.biome_moods(),
            st.story.in_celebration(),
            st.pa_system.is_ducking_music(),
        );
        st.hud
            .set_pa_subtitle_with_tone(st.pa_system.active_subtitle(), st.pa_system.active_tone());
        if !is_auto && st.camera.director_mode() == DirectorMode::GameplayFollow {
            st.soft_look_cooldown_secs = (st.soft_look_cooldown_secs - dt).max(0.0);
            if st.soft_look_cooldown_secs <= 0.0
                && let Some(focus_pos) = Self::find_soft_look_target(st, fpos)
            {
                st.camera.request_beat(CameraBeatRequest {
                    kind: CameraBeatKind::SoftLookAtBias,
                    focus_pos,
                    secondary_pos: None,
                    yaw_rad: st.camera.yaw,
                    bypass: false,
                });
                st.soft_look_cooldown_secs = SOFT_LOOK_COOLDOWN_SECS;
            }
        }

        // Keep the open elevator floor picker synced to live cab movement or auto-close if exited.
        if st.elevator_picker.is_open() {
            let cur_cab = if !st.ferret.is_ragdolled() && st.ferret.mounted_vehicle_idx.is_none() {
                st.elevators
                    .ferret_cab_index(fpos, st.streamer.building_streamer())
            } else {
                None
            };
            if cur_cab.is_none() || cur_cab != st.active_elevator_picker_idx {
                st.elevator_picker.close();
                st.active_elevator_picker_idx = None;
                Self::sync_mouse_capture(st, false);
                st.hud.mark_dirty();
            } else if let Some(eidx) = st.active_elevator_picker_idx
                && let Some((cur, target, move_dir)) = st.elevators.live_floor_state(eidx)
            {
                st.elevator_picker.sync_live_floor(cur, target, move_dir);
            }
        }

        // Build contextual interact prompt into reused scratch buffer at 12 Hz (matching HUD rate)
        // or immediately when input device/bindings change, skipped while any modal is open.
        // Matches trigger_interact priority identically so prompt text always matches the interact action.
        st.prompt_scan_accum_secs += dt;
        let prompt_input_rev = st.input.display_revision();
        let refresh_prompt = !Self::is_modal_open(st)
            && (st.prompt_scan_accum_secs >= PROMPT_SCAN_INTERVAL_SECS
                || st.last_prompt_input_rev != prompt_input_rev);
        if refresh_prompt {
            st.prompt_scan_accum_secs = 0.0;
            st.last_prompt_input_rev = prompt_input_rev;
            st.prompt_buf.clear();
            if st.ferret.mounted_vehicle_idx.is_some() {
                if st.last_mounted_is_trick_ride {
                    if let Some(hint) = st.last_trick_hint {
                        write_fmt(&mut st.prompt_buf, format_args!("{hint}  |  "));
                    }
                    st.input.write_badge(GameAction::Jump, &mut st.prompt_buf);
                    st.prompt_buf.push_str(" Hop  ");
                    st.input.write_badge(GameAction::Attack, &mut st.prompt_buf);
                    st.prompt_buf.push_str(" Whip  ");
                    st.input.write_badge(GameAction::Sprint, &mut st.prompt_buf);
                    st.prompt_buf.push_str(" Bar  ");
                    st.input.write_badge(GameAction::Crouch, &mut st.prompt_buf);
                    st.prompt_buf.push_str(" Manual  ");
                    st.input
                        .write_badge(GameAction::Interact, &mut st.prompt_buf);
                    st.prompt_buf.push_str(" Off");
                } else {
                    st.input
                        .write_badge(GameAction::Interact, &mut st.prompt_buf);
                    st.prompt_buf.push_str(" Hop Off Vehicle");
                }
                st.has_prompt = true;
            } else if st.ferret.grabbed_prop_idx.is_some() {
                st.input
                    .write_badge(GameAction::Interact, &mut st.prompt_buf);
                st.prompt_buf.push_str(" Drop  |  ");
                st.input.write_badge(GameAction::Attack, &mut st.prompt_buf);
                st.prompt_buf
                    .push_str(" Yeet!  (Bring to Golden Hoard Den!)");
                st.has_prompt = true;
            } else if st.ferret.grabbed_npc_id.is_some() {
                let label = st.ferret.grabbed_npc_label.unwrap_or("Person");
                st.input
                    .write_badge(GameAction::Interact, &mut st.prompt_buf);
                write_fmt(&mut st.prompt_buf, format_args!(" Drop {label}  |  "));
                st.input.write_badge(GameAction::Attack, &mut st.prompt_buf);
                st.prompt_buf.push_str(" Yeet!");
                st.has_prompt = true;
            } else if !st.elevator_picker.is_open()
                && let Some(target) = st
                    .elevators
                    .find_interact_target(fpos, st.streamer.building_streamer())
                && format_elevator_prompt(target, st.elevator_picker.is_open(), &mut st.prompt_buf)
            {
                replace_leading_interact_badge(&mut st.prompt_buf, &st.input);
                st.has_prompt = true;
            } else if let Some(near) = st
                .activities
                .nearest_interactable(fpos_arr, BEACON_INTERACT_RADIUS_M)
            {
                let kind_label = match near.kind {
                    InteractableKind::Challenge(_) => "Trial",
                    InteractableKind::Race(_) => "Race",
                };
                st.input
                    .write_badge(GameAction::Interact, &mut st.prompt_buf);
                if near.best_medal.is_earned() {
                    write_fmt(
                        &mut st.prompt_buf,
                        format_args!(
                            " Replay {kind_label}: {} ({})",
                            near.title,
                            near.best_medal.short_label()
                        ),
                    );
                } else {
                    write_fmt(
                        &mut st.prompt_buf,
                        format_args!(" Start {kind_label}: {}", near.title),
                    );
                }
                st.has_prompt = true;
            } else if let Some(g) = st.props.gags.iter().find(|g| {
                let r = g.radius + 1.8;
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
                st.input
                    .write_badge(GameAction::Interact, &mut st.prompt_buf);
                write_fmt(&mut st.prompt_buf, format_args!(" Trigger: {}", g.label));
                st.has_prompt = true;
            } else if let Some((_, vlabel, _)) = st.vehicles.find_nearest(fpos, 5.5) {
                st.input
                    .write_badge(GameAction::Interact, &mut st.prompt_buf);
                write_fmt(&mut st.prompt_buf, format_args!(" Ride {vlabel}"));
                st.has_prompt = true;
            } else {
                let near_prop = st.props.find_nearest_prop(fpos, PROP_BITE_RADIUS_M);
                let near_npc = st.npcs.find_nearest_biteable_npc(fpos, NPC_BITE_RADIUS_M);
                match select_bite_target(near_prop.map(|p| p.2), near_npc.map(|n| n.dist_m)) {
                    Some(BiteTargetChoice::Prop) => {
                        if let Some((_, plabel, _)) = near_prop {
                            st.input
                                .write_badge(GameAction::Interact, &mut st.prompt_buf);
                            write_fmt(&mut st.prompt_buf, format_args!(" Bite {plabel}"));
                            st.has_prompt = true;
                        } else {
                            st.has_prompt = false;
                        }
                    }
                    Some(BiteTargetChoice::Npc) => {
                        if let Some(n) = near_npc {
                            let verb = if n.is_ragdolled {
                                "Drag"
                            } else {
                                "Bite & Drag"
                            };
                            st.input
                                .write_badge(GameAction::Interact, &mut st.prompt_buf);
                            write_fmt(&mut st.prompt_buf, format_args!(" {verb} {}", n.label));
                            st.has_prompt = true;
                        } else {
                            st.has_prompt = false;
                        }
                    }
                    None => {
                        st.has_prompt = false;
                    }
                }
            }
        }

        st.chaos.update(dt);
        let chaos_delta = st.chaos.total_score.saturating_sub(st.prev_chaos_score);
        if chaos_delta > 0 {
            st.activities
                .on_chaos_points(chaos_delta.min(u32::MAX as u64) as u32);
        }
        if st.chaos.combo_mult > 1.0 {
            st.activities.on_combo_mult(st.chaos.combo_mult);
        }
        Self::process_activity_notifications(st);
        st.prev_chaos_score = st.chaos.total_score;
        let hud_pre_camera_ms = hud_t0.elapsed().as_secs_f32() * MS_PER_SEC_F32;

        let cam_t0 = Instant::now();
        Self::update_camera_collision_ray(st, dt, fpos, host);
        timings.camera_ms = cam_t0.elapsed().as_secs_f32() * MS_PER_SEC_F32;

        timings.hud_ms = hud_pre_camera_ms + st.last_hud_render_ms;
        timings.total_physics_ms = total_start.elapsed().as_secs_f32() * MS_PER_SEC_F32;
        st.last_timings = timings;
    }

    /// Canonical world teleport & chunk/landmark streaming helper shared by landmark & journal fast-travel.
    fn apply_world_teleport(
        st: &mut GameState,
        pos: Vector3,
        ferret_yaw: f32,
        cam_yaw: f32,
        target_lm: Option<LandmarkId>,
        sync_all: bool,
    ) {
        Self::clear_grabs(st);
        if st.elevator_picker.is_open() {
            st.elevator_picker.close();
            st.active_elevator_picker_idx = None;
            Self::sync_mouse_capture(st, false);
        }
        if st.props.is_time_frozen() || st.npcs.is_time_frozen() {
            st.time_stop_queue.clear();
            st.props.set_time_frozen(false, &mut st.time_stop_queue);
            st.npcs.set_time_frozen(false, &mut st.time_stop_queue);
        }
        st.time_stop_queue.clear();
        st.props.set_time_scale(1.0);
        st.npcs.set_time_scale(1.0);
        st.ability_vfx
            .pack2
            .release_mjolnir_pin(&mut st.props, &mut st.npcs);
        st.ability_vfx.reset();
        st.ferret.set_mounted_vehicle(None);
        st.ferret.recover_from_ragdoll();
        st.ferret.teleport(pos, ferret_yaw);
        st.prev_vehicle_pos = None;
        st.last_mounted_is_trick_ride = false;
        st.last_trick_in_air = false;
        st.last_trick_combo_count = 0;
        st.last_trick_hint = None;
        st.camera.override_pose = None;
        st.camera.yaw = cam_yaw;
        st.camera.smooth_target = pos + Vector3::new(0.0, 1.1, 0.0);

        st.streamer.set_elevator_priority_floor(None);
        let sev = st.streamer.update(pos, sync_all);
        Self::apply_stream_event(st, sev);
        st.elevators
            .sync_runtime_lifecycle(st.streamer.building_streamer_mut());
        st.ambient_stream_accum_secs = 0.0;
        st.npcs.update_ambient_streaming(pos);

        if let Some(lm) = target_lm {
            let spec = lm.spec();
            st.nearest_landmark = lm;
            st.nearest_dist_m = spec.spawn_offset[0].hypot(spec.spawn_offset[2]);
            st.active_landmark = Some(lm);
            if st.chaos.visit_landmark(lm) {
                st.activities.on_landmark_discovered();
                if !Self::is_automated_run(st) {
                    st.audio.play(SfxKind::LandmarkFanfare, 0.0, -5.0);
                }
            }
        } else {
            let mut best_lm = st.nearest_landmark;
            let mut best_d_sq = f32::MAX;
            for spec in LANDMARKS.iter() {
                let (lm_pos, _) = st.streamer.landmark_world_pose(spec.id);
                let dx = pos.x - lm_pos.x;
                let dz = pos.z - lm_pos.z;
                let d_sq = dx * dx + dz * dz;
                if d_sq < best_d_sq {
                    best_d_sq = d_sq;
                    best_lm = spec.id;
                }
            }
            let best_d = best_d_sq.sqrt();
            let district = st.map.district_at(pos.x, pos.z);
            st.nearest_landmark = best_lm;
            st.nearest_dist_m = best_d;
            st.active_landmark = if (best_d <= LANDMARK_BANNER_RADIUS_M
                && best_lm.spec().district == district)
                || best_d <= LANDMARK_BANNER_OVERRIDE_RADIUS_M
            {
                Some(best_lm)
            } else {
                None
            };
            if best_d_sq < LANDMARK_DISCOVER_RADIUS_SQ_M && st.chaos.visit_landmark(best_lm) {
                st.activities.on_landmark_discovered();
                if !Self::is_automated_run(st) {
                    st.audio.play(SfxKind::LandmarkFanfare, 0.0, -5.0);
                }
            }
        }
        st.hud.mark_dirty();
    }

    fn teleport_to_landmark(st: &mut GameState, lm: LandmarkId, sync_all: bool) {
        let spec = lm.spec();
        let (origin, yaw) = st.streamer.landmark_world_pose(lm);
        let pos = Vector3::new(
            origin.x + spec.spawn_offset[0],
            origin.y + spec.spawn_offset[1] + 0.6,
            origin.z + spec.spawn_offset[2],
        );
        Self::apply_world_teleport(
            st,
            pos,
            yaw + std::f32::consts::PI,
            yaw + 0.25,
            Some(lm),
            sync_all,
        );
    }

    fn apply_stream_event(st: &mut GameState, sev: world::StreamEvent) {
        let mut detached_lookout = false;
        for dead in sev.deactivated {
            if dead == LandmarkId::FireLookout {
                detached_lookout = true;
            }
            Self::clear_grabs(st);
            st.props.detach_landmark(dead);
            st.npcs.despawn_landmark(dead);
        }
        if detached_lookout && st.main_hoard_den.is_mounted() {
            // `MainHoardDen` shares `LandmarkId::FireLookout`; restore it after landmark unload.
            let den = st.main_hoard_den.hoard_den_info();
            if !st
                .props
                .hoard_dens
                .iter()
                .any(|h| h.pos.distance_squared_to(den.pos) < 0.01)
            {
                st.props.hoard_dens.push(den);
            }
        }
        for act in sev.activated {
            let (lm_origin, lm_yaw) = st.streamer.landmark_world_pose(act.id);
            st.props.attach_scene_batch(
                act.scene_props,
                act.spawns.gags,
                act.hoard_den,
                act.resolved_spinners,
                act.id,
            );
            st.npcs
                .spawn_landmark_batch(act.id, lm_origin, lm_yaw, &act.spawns.npcs);
            let mood = st.story.biome_moods()[episode_for_landmark(act.id).index()];
            st.story_overlay.on_landmark_activated(act.id, mood);
        }
        for dead_cave in sev.caves.deactivated {
            st.active_cave_gags.remove(&dead_cave);
        }
        for cave_act in sev.caves.activated {
            st.active_cave_gags.insert(cave_act.id, cave_act.gags);
        }
    }

    fn teleport_to_exact_or_dry_pos(st: &mut GameState, pos: [f32; 3]) {
        Self::teleport_to_exact_or_dry_pos_ex(st, pos, false);
    }

    fn teleport_to_exact_or_dry_pos_ex(st: &mut GameState, pos: [f32; 3], sync_all: bool) {
        let raw = Vector3::new(pos[0], pos[1], pos[2]);
        let y = if pos[1].is_finite() && st.streamer.is_pos_in_cave_or_interior(raw) {
            pos[1]
        } else {
            let ground_y = st.map.height(pos[0], pos[2]);
            if pos[1].is_finite() && pos[1] >= ground_y.max(TELEPORT_MIN_DRY_Y_M) {
                pos[1]
            } else {
                ground_y.max(TELEPORT_MIN_DRY_Y_M) + TELEPORT_GROUND_OFFSET_Y_M
            }
        };
        let ferret_yaw = st.ferret.yaw;
        let cam_yaw = st.camera.yaw;
        Self::apply_world_teleport(
            st,
            Vector3::new(pos[0], y, pos[2]),
            ferret_yaw,
            cam_yaw,
            None,
            sync_all,
        );
    }

    fn teleport_to_world_pos(st: &mut GameState, pos: Vector3, sync_all: bool) {
        let safe_y =
            st.map.height(pos.x, pos.z).max(TELEPORT_MIN_DRY_Y_M) + TELEPORT_GROUND_OFFSET_Y_M;
        let safe_pos = Vector3::new(pos.x, safe_y, pos.z);
        let ferret_yaw = st.ferret.yaw;
        let cam_yaw = st.camera.yaw;
        Self::apply_world_teleport(st, safe_pos, ferret_yaw, cam_yaw, None, sync_all);
    }

    fn trigger_attack(st: &mut GameState) {
        let fpos = st.ferret.pos();
        let fwd = st.ferret.forward();
        st.ferret.attack_timer = 0.34;
        let has_ladle = st.ferret.gear.is_equipped(GearKind::GoldenLadle);
        let power = 16.0 * st.ferret.gear.attack_impulse_mult();

        // Throw held prop cleanly with velocity inheritance & natural spin (freeze-aware)!
        if let Some(pidx) = st.ferret.grabbed_prop_idx.take() {
            st.ferret.grabbed_prop_rid = None;
            if st.props.throw_prop_with_freeze(
                pidx,
                st.ferret.velocity,
                fwd,
                power,
                &mut st.time_stop_queue,
            ) {
                st.audio.play(SfxKind::LadleClang, 0.15, -5.0);
                if st.ferret.ability_state.is_time_stopped() {
                    st.ferret.spawn_burst(
                        fpos + fwd * 1.1 + Vector3::new(0.0, 0.7, 0.0),
                        8,
                        Color::from_rgb(0.84, 0.48, 1.0),
                        4.8,
                        0.12,
                    );
                    st.hud.mark_dirty();
                }
                return;
            }
        }
        // Yeet dragged ragdolled NPC (freeze-aware)!
        let was_chicken = st.ferret.grabbed_npc_is_chicken;
        if let Some(nid) = st.ferret.detach_grabbed_npc() {
            let throw_arr = compute_npc_throw_vel(
                [
                    st.ferret.velocity.x,
                    st.ferret.velocity.y,
                    st.ferret.velocity.z,
                ],
                [fwd.x, fwd.y, fwd.z],
                power,
            );
            let throw_vel = Vector3::new(throw_arr[0], throw_arr[1], throw_arr[2]);
            if st
                .npcs
                .throw_grabbed_npc_with_freeze(nid, throw_vel, &mut st.time_stop_queue)
            {
                st.audio.play(
                    if st.ferret.ability_state.is_time_stopped() {
                        SfxKind::TimeStopTick
                    } else if was_chicken {
                        SfxKind::ChickenCluck
                    } else {
                        SfxKind::NpcYelp
                    },
                    0.12,
                    -4.0,
                );
                st.ferret.spawn_burst(
                    fpos + fwd * 1.1 + Vector3::new(0.0, 0.7, 0.0),
                    8,
                    if st.ferret.ability_state.is_time_stopped() {
                        Color::from_rgb(0.84, 0.48, 1.0)
                    } else {
                        Color::from_rgb(1.0, 0.85, 0.35)
                    },
                    5.5,
                    0.12,
                );
                if st.ferret.ability_state.is_time_stopped() {
                    st.hud.mark_dirty();
                }
                return;
            }
        }

        // Lunge & radial smash!
        if !st.ferret.is_ragdolled() {
            st.ferret.velocity += fwd * 9.5;
        }
        let hit_center = fpos + fwd * 1.4 + Vector3::new(0.0, 0.6, 0.0);
        let p_hits = st.props.apply_radial_impulse_with_freeze(
            hit_center,
            4.6,
            power,
            &mut st.time_stop_queue,
        );
        let n_hits = st.npcs.trigger_ragdoll_in_radius_with_freeze(
            hit_center,
            4.8,
            16.0 * st.ferret.gear.attack_impulse_mult().min(2.2),
            &mut st.time_stop_queue,
        );
        let is_frozen = st.ferret.ability_state.is_time_stopped();
        let chaos_mult = st.ferret.gear.chaos_score_mult();
        let mut played_freeze = false;
        let mut played_chicken = false;
        let mut played_yelp = false;
        for (lm_opt, is_chicken) in &n_hits {
            let pts = scale_chaos_points(if *is_chicken { 140 } else { 200 }, chaos_mult);
            st.chaos.award_ragdoll(
                if is_frozen {
                    "TIME-STOP STRIKE!"
                } else if *is_chicken {
                    "POULTRY PUNT!"
                } else {
                    "RAGDOLL STRIKE!"
                },
                pts,
                *lm_opt,
            );
            if is_frozen {
                if !played_freeze {
                    played_freeze = true;
                    st.audio.play(SfxKind::TimeStopTick, 0.34, -4.0);
                }
            } else if *is_chicken {
                if !played_chicken {
                    played_chicken = true;
                    st.audio.play(SfxKind::ChickenCluck, 0.08, -4.0);
                }
            } else if !played_yelp {
                played_yelp = true;
                st.audio.play(SfxKind::NpcYelp, 0.08, -4.0);
            }
        }
        if !n_hits.is_empty() {
            st.activities.on_ragdoll(n_hits.len() as u32);
        }
        if p_hits > 0 {
            st.activities.on_prop_impact(p_hits as u32);
        }
        if p_hits > 0 || !n_hits.is_empty() || has_ladle {
            Self::mp_broadcast_radial_impulse(st, hit_center, 4.6, power);
            st.audio.play(
                if has_ladle {
                    SfxKind::LadleClang
                } else {
                    SfxKind::WoodCrash
                },
                0.05,
                -4.0,
            );
            st.camera.add_shake(0.28);
            if is_frozen {
                st.ferret
                    .spawn_burst(hit_center, 10, Color::from_rgb(0.84, 0.48, 1.0), 5.2, 0.13);
                st.ferret
                    .spawn_burst(hit_center, 6, Color::from_rgb(1.0, 0.88, 0.28), 4.6, 0.11);
                st.hud.mark_dirty();
            } else {
                st.ferret
                    .spawn_burst(hit_center, 8, Color::from_rgb(1.0, 0.88, 0.25), 5.5, 0.10);
            }
        }
    }

    fn trigger_dook(st: &mut GameState) {
        st.ferret.dook_timer = 0.55;
        st.audio.play(SfxKind::Dook, 0.0, -3.0);
        st.activities.on_dook_burst();
        let fpos = st.ferret.pos();
        let dook_radius_m = 14.0 * st.ferret.gear.dook_radius_mult();
        let scared = st.npcs.startle_in_radius(fpos, dook_radius_m);
        if scared > 0 {
            let pts = scale_chaos_points(60 * scared as u32, st.ferret.gear.chaos_score_mult());
            st.chaos
                .award_stunt("DOOK PANIC!", pts, Some(st.nearest_landmark));
        }
        st.ferret.spawn_burst(
            fpos + Vector3::new(0.0, 0.9, 0.0),
            6,
            Color::from_rgb(1.0, 0.72, 0.92),
            3.8,
            0.10,
        );
        if st.multiplayer.is_active() && st.mp_dook_broadcast_timer <= 0.0 {
            st.multiplayer.send_gameplay_event(GameplayNetEvent::Dook {
                pos_m: [fpos.x, fpos.y, fpos.z],
            });
            st.mp_dook_broadcast_timer = MP_DOOK_BROADCAST_COOLDOWN_SECS;
        }
    }

    fn trigger_interact(st: &mut GameState) {
        // Unmount vehicle cleanly with momentum pop!
        if let Some(vidx) = st.ferret.mounted_vehicle_idx {
            let (vehicle_vel, side_dir) = st.vehicles.mounted_dismount_velocity(vidx);
            st.ferret.set_mounted_vehicle(None);
            st.ferret.velocity = vehicle_vel * DISMOUNT_VEL_INHERIT
                + Vector3::new(0.0, DISMOUNT_UP_VEL_MPS, 0.0)
                + side_dir * DISMOUNT_SIDE_VEL_MPS;
            st.prev_vehicle_pos = None;
            st.last_rider_vel = Vector3::ZERO;
            st.last_mounted_is_trick_ride = false;
            st.last_trick_in_air = false;
            st.last_trick_combo_count = 0;
            st.last_trick_hint = None;
            st.audio.play(SfxKind::Jump, 0.12, -8.0);
            return;
        }
        // Release held prop
        if st.ferret.grabbed_prop_idx.take().is_some() {
            st.ferret.grabbed_prop_rid = None;
            return;
        }
        // Release dragged ragdolled NPC
        if Self::release_grabbed_npc(st) {
            return;
        }
        let fpos = st.ferret.pos();

        // Interact with nearby elevator call panel or open the in-cab floor picker.
        if let Some(target) = st
            .elevators
            .find_interact_target(fpos, st.streamer.building_streamer())
        {
            if st.multiplayer.role() == SessionRole::Client
                && let ElevatorInteractTarget::OutsideCall {
                    elev_idx,
                    floor_idx,
                    ..
                } = target
            {
                if let Some(bidx) = st.elevators.building_idx(elev_idx) {
                    st.multiplayer.send_elevator_call(bidx, floor_idx as u8);
                    st.audio.play(SfxKind::ElevatorButton, 0.0, -6.0);
                    return;
                }
            }
            match st.elevators.interact(target) {
                ElevatorInteractOutcome::OpenedPicker { elev_idx } => {
                    Self::open_elevator_picker(st, elev_idx);
                    return;
                }
                ElevatorInteractOutcome::Called => {
                    st.audio.play(SfxKind::ElevatorButton, 0.0, -6.0);
                    return;
                }
                ElevatorInteractOutcome::None => {}
            }
        }

        // Start a nearby timed district challenge trial or sprint race beacon!
        if let Some(near) = st
            .activities
            .nearest_interactable([fpos.x, fpos.y, fpos.z], BEACON_INTERACT_RADIUS_M)
        {
            let started = match near.kind {
                InteractableKind::Challenge(bidx) => st.activities.start_challenge(bidx).is_some(),
                InteractableKind::Race(ridx) => st.activities.start_race(ridx).is_some(),
            };
            if started {
                Self::process_activity_notifications(st);
                st.ferret.spawn_burst(
                    fpos + Vector3::new(0.0, 1.0, 0.0),
                    10,
                    Color::from_rgb(0.45, 0.95, 1.0),
                    5.5,
                    0.15,
                );
                return;
            }
        }

        // Interactive landmark gag triggers (Cannons, Sonic Amp, Fire Alarm, Aquarium Valve, Bell!)
        let gag_hit = st
            .props
            .gags
            .iter()
            .find(|g| {
                (fpos - g.pos).length() <= g.radius + 1.8
                    && matches!(
                        g.kind,
                        GagKind::Cannon
                            | GagKind::SonicAmp
                            | GagKind::FireAlarm
                            | GagKind::AquariumValve
                            | GagKind::BellShockwave
                    )
            })
            .cloned();
        if let Some(g) = gag_hit {
            st.chaos.award_stunt(g.label, 300, Some(g.landmark));
            st.activities.on_gag_triggered();
            st.story.on_gag_completed(g.landmark, g.kind);
            let p_hits = st.props.apply_radial_impulse_with_freeze(
                g.pos,
                g.radius.max(8.0),
                g.power,
                &mut st.time_stop_queue,
            );
            Self::mp_broadcast_radial_impulse(st, g.pos, g.radius.max(8.0), g.power);
            if p_hits > 0 {
                st.activities.on_prop_impact(p_hits as u32);
            }
            let n_hits = st.npcs.trigger_ragdoll_in_radius_with_freeze(
                g.pos,
                g.radius.max(10.0),
                22.0,
                &mut st.time_stop_queue,
            );
            if !n_hits.is_empty() {
                st.activities.on_ragdoll(n_hits.len() as u32);
            }
            for (lm_opt, is_c) in n_hits {
                st.chaos.award_ragdoll(
                    if is_c {
                        "CHICKEN LAUNCH!"
                    } else {
                        "SHOCKWAVE!"
                    },
                    160,
                    lm_opt,
                );
            }
            if g.kind == GagKind::Cannon {
                Self::enter_ragdoll_clean(st, g.dir * g.power);
                st.audio.play(SfxKind::CannonBoom, 0.0, -1.0);
                st.ferret
                    .spawn_burst(g.pos, 16, Color::from_rgb(0.95, 0.85, 0.72), 9.0, 0.25);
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
            Self::clear_grabs(st);
            st.ferret.recover_from_ragdoll();
            st.ferret.set_mounted_vehicle(Some(vidx));
            st.prev_vehicle_pos = None;
            st.last_mounted_is_trick_ride = st.vehicles.is_trick_ride_idx(vidx);
            st.last_trick_in_air = false;
            st.last_trick_combo_count = 0;
            st.last_trick_hint = None;
            st.activities.on_vehicle_mounted();
            st.chaos.award_stunt(
                &format!("HIJACKED {vlabel}!"),
                150,
                Some(st.nearest_landmark),
            );
            st.audio.play(SfxKind::TrainHorn, 0.05, -5.0);
            return;
        }

        // Bite nearest chaos prop OR bite & drag nearest standing/ragdolled person (whichever is closer!).
        let near_prop = st.props.find_nearest_prop(fpos, PROP_BITE_RADIUS_M);
        let near_npc = st.npcs.find_nearest_biteable_npc(fpos, NPC_BITE_RADIUS_M);
        match select_bite_target(near_prop.map(|p| p.2), near_npc.map(|n| n.dist_m)) {
            Some(BiteTargetChoice::Prop) => {
                if let Some((pidx, plabel, _)) = near_prop {
                    st.ferret.grabbed_prop_idx = Some(pidx);
                    st.ferret.grabbed_prop_rid = st.props.prop_rid(pidx);
                    Self::record_grabbed_prop_story(st, pidx);
                    st.chaos
                        .award_stunt(&format!("YOINKED {plabel}!"), 35, None);
                    st.audio.play(SfxKind::Dook, 0.35, -8.0);
                }
            }
            Some(BiteTargetChoice::Npc) => {
                if let Some(target) = near_npc {
                    let mouth_pos = st.ferret.bite_drag_anchor();
                    let npc_pos = st.npcs.npc_current_pos(target.id).unwrap_or(fpos);
                    let to_ferret = Vector3::new(fpos.x - npc_pos.x, 0.0, fpos.z - npc_pos.z);
                    let pull_dir = if to_ferret.length_squared() > 1e-4 {
                        to_ferret.normalized()
                    } else {
                        -st.ferret.forward()
                    };
                    if let Some(info) = st.npcs.bite_and_grab_npc(target.id, mouth_pos, pull_dir) {
                        st.ferret.attach_grabbed_npc(
                            info.id,
                            info.label,
                            info.is_chicken,
                            info.collision_bodies,
                        );
                        if info.newly_ragdolled {
                            let (stunt, pts) = if info.is_chicken {
                                ("CHICKEN CHOMP!", 120)
                            } else {
                                ("ANKLE BITER!", 180)
                            };
                            st.chaos.award_ragdoll(stunt, pts, info.landmark);
                            st.activities.on_ragdoll(1);
                        } else {
                            st.chaos.award_stunt(
                                &format!("SNAGGED {}!", info.label),
                                65,
                                info.landmark,
                            );
                        }
                        st.audio.play(
                            if info.is_chicken {
                                SfxKind::ChickenCluck
                            } else {
                                SfxKind::NpcYelp
                            },
                            0.22,
                            -5.5,
                        );
                        st.ferret.spawn_burst(
                            mouth_pos,
                            6,
                            Color::from_rgb(1.0, 0.88, 0.40),
                            4.2,
                            0.10,
                        );
                    }
                }
            }
            None => {}
        }
    }

    fn step_perf_bench(st: &mut GameState, dt: f32, host: &Gd<Node3D>, viewport_rid: Option<Rid>) {
        if st.bench_finished || !st.prewarm_done {
            return;
        }
        let Some(cmd) = st
            .bench_runner
            .as_mut()
            .and_then(PerfBenchRunner::next_command)
        else {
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
            Self::teleport_to_landmark(st, lm, false);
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
            let (origin, yaw) = st.streamer.landmark_world_pose(lm);
            let fpos = world::builders::local_to_world(
                origin,
                yaw,
                Vector3::new(local_pos[0], local_pos[1], local_pos[2]),
            );
            st.ferret.teleport(fpos, yaw + yaw_off);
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
                    let (origin, yaw) = st.streamer.landmark_world_pose(landmark);
                    Some((
                        world::builders::local_to_world(
                            origin,
                            yaw,
                            Vector3::new(pos[0], pos[1], pos[2]),
                        ),
                        world::builders::local_to_world(
                            origin,
                            yaw,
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
            Self::enter_ragdoll_clean(st, Vector3::new(imp[0], imp[1], imp[2]));
        }

        let move_world = Vector3::new(
            cmd.move_input_world[0],
            cmd.move_input_world[1],
            cmd.move_input_world[2],
        );
        let sprint = cmd.sprint_target_xz.is_some();
        Self::step_simulation(
            st,
            dt,
            move_world,
            sprint,
            false,
            false,
            false,
            0.0,
            0.0,
            false,
            TrickInput::default(),
            host,
        );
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

    fn step_smoke_test(st: &mut GameState, dt: f32, host: &Gd<Node3D>, viewport_rid: Option<Rid>) {
        if !st.prewarm_done {
            return;
        }
        st.smoke_frame += 1;
        let f = st.smoke_frame;
        let move_w = if f < 20 {
            Vector3::new(0.0, 0.0, 1.0)
        } else {
            Vector3::ZERO
        };
        let crouch = f >= 12 && f < 18;
        let jump_just = f == 22;

        if f == 25 {
            Self::trigger_dook(st);
        }
        if f == 28 {
            Self::trigger_attack(st);
        }
        if f == 32 {
            let fwd = st.ferret.forward();
            Self::enter_ragdoll_clean(st, fwd * 6.0 + Vector3::new(0.0, 5.0, 0.0));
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
            (160, LandmarkId::FoodTruckPlaza),
            (166, LandmarkId::MetroSkybridgePlaza),
        ];
        let mut teleport_stream_ms = 0.0_f32;
        for &(tf, lm) in tour {
            if f == tf {
                let t0 = Instant::now();
                Self::teleport_to_landmark(st, lm, false);
                teleport_stream_ms = t0.elapsed().as_secs_f32() * MS_PER_SEC_F32;
                Self::trigger_attack(st);
                godot_print!(
                    "SMOKE frame={f} teleport={:?} chunks={} landmarks={} props={} npcs={} traffic={}/{} peds={}+{} score={}",
                    lm,
                    st.streamer.loaded_chunk_count(),
                    st.streamer.loaded_landmark_count(),
                    st.props.props.len(),
                    st.npcs.npcs.len(),
                    st.vehicles.active_traffic_visual_count(),
                    st.vehicles.traffic_vehicle_count(),
                    st.npcs.active_path_pedestrian_count(),
                    st.npcs.active_building_roam_count(),
                    st.chaos.total_score
                );
            }
        }

        Self::step_simulation(
            st,
            dt,
            move_w,
            false,
            jump_just,
            false,
            crouch,
            0.0,
            0.0,
            false,
            TrickInput::default(),
            host,
        );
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
        st.smoke_physics_history
            .push(sample.timings.total_physics_ms);
        st.smoke_worst_stream_ms = st.smoke_worst_stream_ms.max(sample.timings.stream_ms);
        st.last_sample = Some(sample);

        if f == 170 {
            let phys_stats = st.smoke_physics_history.stats();
            let traffic_dist_m = st.vehicles.total_traffic_distance_m();
            let ped_dist_m = st.npcs.total_pedestrian_distance_m();
            if traffic_dist_m <= 1.0 {
                godot_error!(
                    "SMOKE TRAVERSAL FAILURE: road vehicles did not move (dist={traffic_dist_m:.2}m)"
                );
            }
            if ped_dist_m <= 1.0 {
                godot_error!(
                    "SMOKE TRAVERSAL FAILURE: pedestrians did not move (dist={ped_dist_m:.2}m)"
                );
            }
            godot_print!(
                "SMOKE TEST PASSED! Discovered={}/{} Trophies={}/{} Rings={}/{} Trials={}/{} Races={}/{} Tasks={}/{} Score={} Ragdolls={}",
                st.chaos.discovered_count(),
                LandmarkId::COUNT,
                st.activities.trophies_found_count(),
                st.activities.layout().trophies.len(),
                st.activities.rings_cleared_count(),
                st.activities.layout().rings.len(),
                st.activities.challenges_completed_count(),
                st.activities.layout().challenges.len(),
                st.activities.races_completed_count(),
                RACE_COUNT,
                st.activities.tasks_completed_count(),
                TASK_COUNT,
                st.chaos.total_score,
                st.chaos.total_ragdolls
            );
            godot_print!(
                "SMOKE TRAVERSAL: traffic_total={} traffic_vis={} traffic_dist={:.1}m world_peds={} active_path_peds={} active_building_roam={} ped_dist={:.1}m",
                st.vehicles.traffic_vehicle_count(),
                st.vehicles.active_traffic_visual_count(),
                traffic_dist_m,
                st.npcs.pedestrian_sim_count(),
                st.npcs.active_path_pedestrian_count(),
                st.npcs.active_building_roam_count(),
                ped_dist_m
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
            let mut tree = host.get_tree();
            tree.quit();
        }
    }

    fn save_viewport_png(dir: &str, name: &str, host: &Gd<Node3D>) {
        if let Some(vp) = host.get_viewport() {
            if let Some(tex) = vp.get_texture() {
                if let Some(img) = tex.get_image() {
                    let path = format!("{dir}/{name}");
                    if let Err(err) = std::fs::create_dir_all(dir) {
                        godot_error!("Failed to create screenshot directory '{dir}': {err}");
                        return;
                    }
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
        let prev_shot = st.capture_shot;

        match st.capture_shot {
            0 => {
                // Shot 1: Apple Orchard & Farm Market (Concept Art #4 vibe!)
                if st.capture_frame == 1 {
                    st.hud.set_map_visible(false);
                    let lm = LandmarkId::AppleOrchardMarket;
                    Self::teleport_to_landmark(st, lm, true);
                    let (origin, yaw) = st.streamer.landmark_world_pose(lm);
                    let fpos =
                        world::builders::local_to_world(origin, yaw, Vector3::new(1.5, 0.4, 14.5));
                    st.ferret.teleport(fpos, yaw + 1.1);
                    let cam_pos =
                        world::builders::local_to_world(origin, yaw, Vector3::new(12.0, 5.5, 24.0));
                    let look_at =
                        world::builders::local_to_world(origin, yaw, Vector3::new(-6.0, 3.5, 2.0));
                    st.camera.override_pose = Some((cam_pos, look_at));
                }
                if st.capture_frame >= 14 {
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
                    Self::teleport_to_landmark(st, lm, true);
                    let (origin, yaw) = st.streamer.landmark_world_pose(lm);
                    let fpos =
                        world::builders::local_to_world(origin, yaw, Vector3::new(-1.8, 0.5, 0.2));
                    st.ferret.teleport(fpos, yaw + 0.65);
                    st.ferret.attack_timer = 0.25;
                    let cam_pos =
                        world::builders::local_to_world(origin, yaw, Vector3::new(-0.4, 2.4, -5.8));
                    let look_at =
                        world::builders::local_to_world(origin, yaw, Vector3::new(0.0, 2.1, 6.0));
                    st.camera.override_pose = Some((cam_pos, look_at));
                    // Knock the hero bust slightly & startle patrons for dynamic chaos frame!
                    let bust_c =
                        world::builders::local_to_world(origin, yaw, Vector3::new(0.0, 2.0, 0.0));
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
                    Self::teleport_to_landmark(st, LandmarkId::ObservationDome, true);
                    let cam_pos = Vector3::new(920.0, 145.0, 360.0);
                    let look_at = Vector3::new(1520.0, 24.0, -180.0);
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
                    Self::teleport_to_landmark(st, lm, true);
                    let (origin, _) = st.streamer.landmark_world_pose(lm);
                    st.ferret
                        .teleport(Vector3::new(origin.x, origin.y + 1.2, origin.z + 10.0), 0.3);
                    Self::enter_ragdoll_clean(st, Vector3::new(2.0, 5.5, 3.0));
                    st.camera.override_pose = Some((
                        Vector3::new(origin.x - 16.0, origin.y + 11.0, origin.z + 32.0),
                        Vector3::new(origin.x, origin.y + 2.0, origin.z - 2.0),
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
                st.chaos.toast = None;
                st.hud.set_map_visible(true);
                if st.capture_frame == 1 {
                    st.ferret.recover_from_ragdoll();
                    st.debug_overlay.set_mode(DebugOverlayMode::Off);
                    st.hud.mark_dirty();
                    let fpos = st.ferret.pos();
                    let district = st.map.district_at(fpos.x, fpos.z);
                    st.hud.force_refresh(
                        &st.chaos,
                        &st.activities,
                        &st.ferret.gear,
                        district,
                        st.active_landmark,
                        st.nearest_landmark,
                        st.nearest_dist_m,
                        fpos,
                        None,
                        &st.input,
                    );
                }
                if st.capture_render_frames >= 4 && st.capture_frame >= 8 {
                    Self::save_viewport_png(&dir, "05_master_map_overlay.png", host);
                    st.hud.set_map_visible(false);
                    st.hud.mark_dirty();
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
                    Self::teleport_to_landmark(st, lm, true);
                    let (origin, yaw) = st.streamer.landmark_world_pose(lm);
                    let fpos =
                        world::builders::local_to_world(origin, yaw, Vector3::new(-1.8, 0.5, 0.2));
                    st.ferret.teleport(fpos, yaw + 0.65);
                    st.ferret.attack_timer = 0.25;
                    let cam_pos =
                        world::builders::local_to_world(origin, yaw, Vector3::new(-0.4, 2.4, -5.8));
                    let look_at =
                        world::builders::local_to_world(origin, yaw, Vector3::new(0.0, 2.1, 6.0));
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
            6 => {
                // Shot 7: SW Twin Waterfalls & Cove Pool (Scenic Falls amphitheater!)
                if st.capture_frame == 1 {
                    st.debug_overlay.set_mode(DebugOverlayMode::Off);
                    st.hud.set_map_visible(false);
                    st.chaos.toast = None;
                    st.hud.mark_dirty();
                    Self::teleport_to_landmark(st, LandmarkId::ScenicFallsViewpoint, true);
                    let cam_pos = Vector3::new(-1390.0, 26.0, 1020.0);
                    let look_at = Vector3::new(-1425.0, 14.0, 640.0);
                    st.camera.override_pose = Some((cam_pos, look_at));
                }
                if st.capture_frame >= 14 {
                    Self::save_viewport_png(&dir, "07_scenic_falls.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            7 => {
                // Shot 8: Flowing 3D River Beneath Covered Bridge + Rural Valley Bluff Vista!
                if st.capture_frame == 1 {
                    st.debug_overlay.set_mode(DebugOverlayMode::Off);
                    st.hud.set_map_visible(false);
                    st.chaos.toast = None;
                    st.hud.mark_dirty();
                    Self::teleport_to_landmark(st, LandmarkId::CoveredBridge, true);
                    let cam_x = -355.0_f32;
                    let cam_z = 315.0_f32;
                    let cam_y = st
                        .map
                        .river_water_y(cam_x, cam_z)
                        .max(st.map.height(cam_x, cam_z))
                        + 10.5;
                    let bridge_y = st.map.river_water_y(-425.0, 225.0) + 4.0;
                    st.camera.override_pose = Some((
                        Vector3::new(cam_x, cam_y, cam_z),
                        Vector3::new(-425.0, bridge_y, 225.0),
                    ));
                }
                if st.capture_frame >= 14 {
                    Self::save_viewport_png(&dir, "08_river_covered_bridge.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            8 => {
                // Shot 9: North Rural highway coastal turnaround terminus + honest Exploring Rural HUD.
                if st.capture_frame == 1 {
                    st.debug_overlay.set_mode(DebugOverlayMode::Off);
                    st.hud.set_map_visible(false);
                    st.chaos.toast = None;
                    st.hud.mark_dirty();
                    let h0 = st.map.highway[0];
                    let h1 = st.map.highway[1];
                    let dir = Vector2::new(h1[0] - h0[0], h1[1] - h0[1]).normalized();
                    let gy = st.map.height(h0[0], h0[1]);
                    let yaw = dir.x.atan2(dir.y);
                    st.ferret
                        .teleport(Vector3::new(h0[0], gy + 0.9, h0[1]), yaw);
                    st.active_landmark = None;
                    let cam_pos =
                        Vector3::new(h0[0] - dir.x * 26.0, gy + 10.5, h0[1] - dir.y * 26.0);
                    let look_at =
                        Vector3::new(h0[0] + dir.x * 16.0, gy + 1.0, h0[1] + dir.y * 16.0);
                    st.camera.override_pose = Some((cam_pos, look_at));
                }
                if st.capture_frame >= 14 {
                    Self::save_viewport_png(&dir, "09_north_rural_highway_end.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            9 => {
                // Shot 10: Planetarium exterior + Northern Highway Bridge solid embankment & flush approach.
                if st.capture_frame == 1 {
                    st.debug_overlay.set_mode(DebugOverlayMode::Off);
                    st.hud.set_map_visible(false);
                    st.chaos.toast = None;
                    st.hud.mark_dirty();
                    let lm = LandmarkId::Planetarium;
                    Self::teleport_to_landmark(st, lm, true);
                    let (origin, yaw) = st.streamer.landmark_world_pose(lm);
                    st.ferret.teleport(
                        world::builders::local_to_world(origin, yaw, Vector3::new(0.0, 0.6, 20.0)),
                        yaw + std::f32::consts::PI,
                    );
                    let bridge = &st.map.bridges[0];
                    let cam_pos = Vector3::new(origin.x + 12.0, origin.y + 42.0, origin.z + 52.0);
                    let look_at = Vector3::new(
                        (origin.x + bridge.start[0]) * 0.5,
                        12.0,
                        (origin.z + bridge.start[1]) * 0.5,
                    );
                    st.camera.override_pose = Some((cam_pos, look_at));
                }
                if st.capture_frame >= 14 {
                    Self::save_viewport_png(&dir, "10_planetarium_north_bridge.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            10 => {
                // Shot 11: Coastal Lighthouse wrap-around stair/beam + smooth Megalopolis shore & skyline.
                if st.capture_frame == 1 {
                    st.debug_overlay.set_mode(DebugOverlayMode::Off);
                    st.hud.set_map_visible(false);
                    st.chaos.toast = None;
                    st.hud.mark_dirty();
                    let lm = LandmarkId::CoastalLighthouse;
                    Self::teleport_to_landmark(st, lm, true);
                    let (origin, yaw) = st.streamer.landmark_world_pose(lm);
                    let cam_pos = world::builders::local_to_world(
                        origin,
                        yaw,
                        Vector3::new(10.0, 22.0, 34.0),
                    );
                    let look_at = world::builders::local_to_world(
                        origin,
                        yaw,
                        Vector3::new(-4.0, 14.0, -20.0),
                    );
                    st.camera.override_pose = Some((cam_pos, look_at));
                }
                if st.capture_frame >= 14 {
                    Self::save_viewport_png(&dir, "11_lighthouse_megalopolis_coast.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            11 => {
                // Shot 12: Observation Dome clean plaza + close view of Red Solo Cup rim & Golden Ladle.
                if st.capture_frame == 1 {
                    st.debug_overlay.set_mode(DebugOverlayMode::Off);
                    st.hud.set_map_visible(false);
                    st.chaos.toast = None;
                    st.hud.mark_dirty();
                    let lm = LandmarkId::ObservationDome;
                    Self::teleport_to_landmark(st, lm, true);
                    let (origin, yaw) = st.streamer.landmark_world_pose(lm);
                    let fpos =
                        world::builders::local_to_world(origin, yaw, Vector3::new(0.0, 0.55, 24.0));
                    st.ferret.teleport(fpos, yaw + 0.55);
                    let cam_pos =
                        world::builders::local_to_world(origin, yaw, Vector3::new(1.8, 2.0, 28.5));
                    let look_at =
                        world::builders::local_to_world(origin, yaw, Vector3::new(-0.3, 1.8, 12.0));
                    st.camera.override_pose = Some((cam_pos, look_at));
                }
                if st.capture_frame >= 14 {
                    Self::save_viewport_png(&dir, "12_observation_dome_plaza.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            12 => {
                // Shot 13: Low-elevated view along Central Suspension Bridge & Urban west approach showcasing road traffic & walkway pedestrians.
                if st.capture_frame == 1 {
                    st.debug_overlay.set_mode(DebugOverlayMode::Off);
                    st.hud.set_map_visible(false);
                    st.chaos.toast = None;
                    st.hud.mark_dirty();
                    let bridge = st.map.bridges[1];
                    let dx = bridge.end[0] - bridge.start[0];
                    let dz = bridge.end[1] - bridge.start[1];
                    let span_len = dx.hypot(dz).max(1.0);
                    let ux = dx / span_len;
                    let uz = dz / span_len;
                    let rx = -uz;
                    let rz = ux;

                    // Keep ferret on dry Urban west approach so HUD reads Urban and 240m streaming covers the bridge deck.
                    let fx = bridge.start[0] - ux * 36.0;
                    let fz = bridge.start[1] - uz * 36.0;
                    let fy = world::road_graph::road_surface_y(&st.map, fx, fz);
                    let focus = Vector3::new(fx, fy + 0.65, fz);
                    st.ferret.teleport(focus, ux.atan2(uz));
                    let sev = st.streamer.update(focus, true);
                    Self::apply_stream_event(st, sev);
                    st.npcs.update_ambient_streaming(focus);

                    let cam_x = bridge.start[0] - ux * 18.0 + rx * 10.5;
                    let cam_z = bridge.start[1] - uz * 18.0 + rz * 10.5;
                    let cam_y = world::road_graph::road_surface_y(&st.map, cam_x, cam_z)
                        .max(bridge.deck_height)
                        + 9.5;
                    let look_x = bridge.start[0] + ux * 105.0;
                    let look_z = bridge.start[1] + uz * 105.0;
                    let look_y = world::road_graph::road_surface_y(&st.map, look_x, look_z) + 2.2;
                    st.camera.override_pose = Some((
                        Vector3::new(cam_x, cam_y, cam_z),
                        Vector3::new(look_x, look_y, look_z),
                    ));
                }
                if st.capture_frame >= 24 {
                    Self::save_viewport_png(&dir, "13_road_traffic_highway_bridge.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            13 => {
                // Shot 14: Street/sidewalk-level view along Urban Harbor Avenue (Fountain Square -> Aquarium/Boardwalk) showing close-up pedestrians + driving road traffic.
                if st.capture_frame == 1 {
                    st.debug_overlay.set_mode(DebugOverlayMode::Off);
                    st.hud.set_map_visible(false);
                    st.chaos.toast = None;
                    st.hud.mark_dirty();
                    let focus_x = 980.0_f32;
                    let focus_z = 198.0_f32;
                    let focus_y =
                        world::pedestrian_paths::pedestrian_surface_y(&st.map, focus_x, focus_z);
                    let focus = Vector3::new(focus_x, focus_y + 0.65, focus_z);
                    st.ferret.teleport(focus, 1.2);
                    let sev = st.streamer.update(focus, true);
                    Self::apply_stream_event(st, sev);
                    st.npcs.update_ambient_streaming(focus);

                    let cam_x = 945.0_f32;
                    let cam_z = 175.0_f32;
                    let cam_y = world::road_graph::road_surface_y(&st.map, cam_x, cam_z) + 5.2;
                    let look_x = 1055.0_f32;
                    let look_z = 224.0_f32;
                    let look_y = world::road_graph::road_surface_y(&st.map, look_x, look_z) + 1.8;
                    st.camera.override_pose = Some((
                        Vector3::new(cam_x, cam_y, cam_z),
                        Vector3::new(look_x, look_y, look_z),
                    ));
                }
                if st.capture_frame >= 24 {
                    Self::save_viewport_png(&dir, "14_urban_paths_pedestrians.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            14 => {
                // Shot 15: Inside City Art Museum wide gallery + mezzanine view showing patrons and guards roaming indoors.
                if st.capture_frame == 1 {
                    st.debug_overlay.set_mode(DebugOverlayMode::Off);
                    st.hud.set_map_visible(false);
                    st.chaos.toast = None;
                    st.hud.mark_dirty();
                    let lm = LandmarkId::CityArtMuseum;
                    Self::teleport_to_landmark(st, lm, true);
                    let (origin, yaw) = st.streamer.landmark_world_pose(lm);
                    let fpos =
                        world::builders::local_to_world(origin, yaw, Vector3::new(3.5, 0.5, 6.2));
                    st.ferret.teleport(fpos, yaw - 0.65);
                    let cam_pos =
                        world::builders::local_to_world(origin, yaw, Vector3::new(10.5, 4.4, 8.6));
                    let look_at =
                        world::builders::local_to_world(origin, yaw, Vector3::new(-6.0, 2.4, -4.5));
                    st.camera.override_pose = Some((cam_pos, look_at));
                }
                if st.capture_frame >= 24 {
                    Self::save_viewport_png(&dir, "15_building_interior_people.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            15 => {
                // Shot 16: Lush meadow grass close-up matching the reference frame (curved road on left, grass, flowering bushes, trees, far rolling hills).
                if st.capture_frame == 1 {
                    st.debug_overlay.set_mode(DebugOverlayMode::Off);
                    st.hud.set_map_visible(false);
                    st.chaos.toast = None;
                    st.hud.mark_dirty();
                    let road = st.map.secondary_roads.get(3).filter(|pts| pts.len() >= 4);
                    let (fpos, fyaw, cam_pos, look_at) = if let Some(pts) = road {
                        let idx = (pts.len() * 3) / 5;
                        let p = pts[idx];
                        let next = pts[(idx + 1).min(pts.len() - 1)];
                        let dx = next[0] - p[0];
                        let dz = next[1] - p[1];
                        let len = dx.hypot(dz).max(1.0);
                        let fwd = Vector2::new(dx / len, dz / len);
                        let right = Vector2::new(-fwd.y, fwd.x);
                        let fx = p[0] + right.x * 12.6 - fwd.x * 3.8;
                        let fz = p[1] + right.y * 12.6 - fwd.y * 3.8;
                        let fy = st.map.height(fx, fz);
                        let cx = fx + right.x * 1.4 - fwd.x * 5.0;
                        let cz = fz + right.y * 1.4 - fwd.y * 5.0;
                        let cy = st.map.height(cx, cz) + 2.05;
                        let lx = p[0] + right.x * 9.5 + fwd.x * 26.0;
                        let lz = p[1] + right.y * 9.5 + fwd.y * 26.0;
                        let ly = st.map.height(lx, lz) + 2.40;
                        (
                            Vector3::new(fx, fy + 0.45, fz),
                            fwd.x.atan2(fwd.y),
                            Vector3::new(cx, cy, cz),
                            Vector3::new(lx, ly, lz),
                        )
                    } else {
                        let orch = LandmarkId::AppleOrchardMarket.spec();
                        let fx = orch.x + 12.0;
                        let fz = orch.z + 24.0;
                        let fy = st.map.height(fx, fz);
                        (
                            Vector3::new(fx, fy + 0.45, fz),
                            0.2,
                            Vector3::new(fx + 2.5, fy + 2.2, fz + 6.5),
                            Vector3::new(fx - 4.0, fy + 1.8, fz - 28.0),
                        )
                    };
                    Self::apply_world_teleport(st, fpos, fyaw, fyaw, None, true);
                    st.camera.override_pose = Some((cam_pos, look_at));
                    st.grass_field.update(cam_pos, fpos);
                }
                if st.capture_frame >= 18 {
                    Self::save_viewport_png(&dir, "07_meadow_grass_trees_closeup.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            16 => {
                // Shot 17: Wide scenic vista across dense Frontier pine forests and rolling sunlit meadow slopes.
                if st.capture_frame == 1 {
                    st.debug_overlay.set_mode(DebugOverlayMode::Off);
                    st.hud.set_map_visible(false);
                    st.chaos.toast = None;
                    st.hud.mark_dirty();
                    let cx = -1110.0_f32;
                    let cz = -165.0_f32;
                    let cy = st.map.height(cx, cz) + 28.0;
                    let fpos = Vector3::new(
                        cx - 24.0,
                        st.map.height(cx - 24.0, cz - 24.0) + 0.5,
                        cz - 24.0,
                    );
                    Self::apply_world_teleport(st, fpos, -2.35, -2.35, None, true);
                    let lx = -1440.0_f32;
                    let lz = -490.0_f32;
                    let ly = st.map.height(lx, lz) + 12.0;
                    let cam_pos = Vector3::new(cx, cy, cz);
                    st.camera.override_pose = Some((cam_pos, Vector3::new(lx, ly, lz)));
                    st.grass_field.update(cam_pos, fpos);
                }
                if st.capture_frame >= 18 {
                    Self::save_viewport_png(&dir, "08_frontier_dense_forest.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            _ => {
                godot_print!("ALL 17 SHOWCASE SCREENSHOTS CAPTURED!");
                let mut tree = host.get_tree();
                tree.quit();
            }
        }
        if st.capture_shot != prev_shot {
            st.capture_render_frames = 0;
        }

        Self::step_simulation(
            st,
            dt,
            Vector3::ZERO,
            false,
            false,
            false,
            false,
            0.0,
            0.0,
            false,
            TrickInput::default(),
            host,
        );
    }

    fn step_capture_vehicles(st: &mut GameState, dt: f32, host: &Gd<Node3D>) {
        if !st.prewarm_done {
            return;
        }
        let dir = match st.capture_vehicles_dir.clone() {
            Some(d) => d,
            None => return,
        };
        st.capture_frame += 1;

        match st.capture_shot {
            0..=11 => {
                let kind = RoadVehicleKind::ALL[st.capture_shot];
                if st.capture_frame == 1 {
                    if st.vehicle_studio.is_none() {
                        let mut host_mut = host.clone();
                        st.vehicle_studio = Some(VehicleStudioRig::new(&mut host_mut));
                        st.hud.layer.set_visible(false);
                        st.hud.set_map_visible(false);
                        st.ferret.body.set_visible(false);
                        st.camera.camera.set_fov(STUDIO_FOV_DEG);
                    }
                    if let Some(rig) = &mut st.vehicle_studio {
                        let mesh = st.vehicles.road_vehicle_mesh(kind);
                        let pose = rig.stage_single(kind, mesh);
                        st.camera.override_pose = Some(pose);
                    }
                }
                if st.capture_frame >= 8 {
                    let filename = format!("{:02}_{}.png", st.capture_shot + 1, kind.slug());
                    Self::save_viewport_png(&dir, &filename, host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            12 => {
                if st.capture_frame == 1 {
                    if let Some(rig) = &mut st.vehicle_studio {
                        let entries = RoadVehicleKind::UTILITY_SIX
                            .map(|k| (k, st.vehicles.road_vehicle_mesh(k)));
                        let pose = rig.stage_group_sheet(&entries);
                        st.camera.override_pose = Some(pose);
                    }
                }
                if st.capture_frame >= 8 {
                    Self::save_viewport_png(&dir, "13_studio_group_utility.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            13 => {
                if st.capture_frame == 1 {
                    if let Some(rig) = &mut st.vehicle_studio {
                        let entries = RoadVehicleKind::RETRO_SIX
                            .map(|k| (k, st.vehicles.road_vehicle_mesh(k)));
                        let pose = rig.stage_group_sheet(&entries);
                        st.camera.override_pose = Some(pose);
                    }
                }
                if st.capture_frame >= 8 {
                    Self::save_viewport_png(&dir, "14_studio_group_retro.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            14 => {
                // World Shot 1: Exact launch camera framing showing all 12 vehicles right near spawn.
                if st.capture_frame == 1 {
                    if let Some(rig) = st.vehicle_studio.take() {
                        rig.shutdown();
                    }
                    st.camera.camera.set_fov(GAMEPLAY_FOV_DEG);
                    st.hud.layer.set_visible(true);
                    st.ferret.body.set_visible(true);
                    st.camera.override_pose = Some((
                        Vector3::new(-349.3, 10.2, -111.1),
                        Vector3::new(-380.0, 7.5, -113.0),
                    ));
                }
                if st.capture_frame >= 12 {
                    Self::save_viewport_png(&dir, "15_showcase_from_spawn.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            15 => {
                // World Shot 2: Elevated overview of the 2x6 Island Auto Showcase Lot.
                if st.capture_frame == 1 {
                    st.hud.layer.set_visible(false);
                    st.camera.override_pose = Some((
                        Vector3::new(-374.0, 18.0, -90.0),
                        Vector3::new(-400.0, 7.2, -104.0),
                    ));
                }
                if st.capture_frame >= 10 {
                    Self::save_viewport_png(&dir, "16_showcase_overview.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            16 => {
                // World Shot 3: Ground-level hero close-up of the showcase lot.
                if st.capture_frame == 1 {
                    st.camera.override_pose = Some((
                        Vector3::new(-383.0, 9.2, -97.0),
                        Vector3::new(-398.0, 7.2, -104.0),
                    ));
                }
                if st.capture_frame >= 10 {
                    Self::save_viewport_png(&dir, "17_showcase_closeup.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            _ => {
                godot_print!("ALL 17 VEHICLE VERIFICATION SCREENSHOTS CAPTURED!");
                let mut tree = host.get_tree();
                tree.quit();
            }
        }

        Self::step_simulation(
            st,
            dt,
            Vector3::ZERO,
            false,
            false,
            false,
            false,
            0.0,
            0.0,
            false,
            TrickInput::default(),
            host,
        );
    }

    fn step_capture_people(st: &mut GameState, dt: f32, host: &Gd<Node3D>) {
        if !st.prewarm_done {
            return;
        }
        let dir = match st.capture_people_dir.clone() {
            Some(d) => d,
            None => return,
        };
        st.capture_frame += 1;

        match st.capture_shot {
            0..=4 => {
                let sheet_idx = st.capture_shot;
                if st.capture_frame == 1 {
                    if st.people_studio.is_none() {
                        let mut host_mut = host.clone();
                        st.people_studio = Some(PeopleStudioRig::new(&mut host_mut));
                        st.hud.layer.set_visible(false);
                        st.hud.set_map_visible(false);
                        st.ferret.body.set_visible(false);
                        st.camera.camera.set_fov(PEOPLE_STUDIO_FOV_DEG);
                    }
                    if let Some(rig) = &mut st.people_studio {
                        let kinds = PersonKind::sheet_kinds(sheet_idx);
                        let entries = kinds.map(|k| (k, st.npcs.person_mesh(k)));
                        let pose = rig.stage_contact_sheet(&entries);
                        st.camera.override_pose = Some(pose);
                    }
                }
                if st.capture_frame >= 8 {
                    Self::save_viewport_png(&dir, PEOPLE_SHEET_FILENAMES[sheet_idx], host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            5 => {
                // World Shot 1: Exact launch camera framing showing all 30 people + 12 vehicles behind them.
                if st.capture_frame == 1 {
                    if let Some(rig) = st.people_studio.take() {
                        rig.shutdown();
                    }
                    st.camera.camera.set_fov(GAMEPLAY_FOV_DEG);
                    st.hud.layer.set_visible(true);
                    st.ferret.body.set_visible(true);
                    st.camera.override_pose = Some((
                        Vector3::new(-349.3, 10.2, -111.1),
                        Vector3::new(-380.0, 7.5, -113.0),
                    ));
                }
                if st.capture_frame >= 12 {
                    Self::save_viewport_png(&dir, "06_people_from_spawn.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            6 => {
                // World Shot 2: Elevated 3/4 overview aligned with the spawn-facing promenade axis.
                if st.capture_frame == 1 {
                    st.hud.layer.set_visible(false);
                    let gy = st
                        .map
                        .height(PEOPLE_SHOWCASE_ANCHOR_XZ[0], PEOPLE_SHOWCASE_ANCHOR_XZ[1]);
                    st.camera.override_pose = Some((
                        Vector3::new(-363.5, gy + 5.2, -104.2),
                        Vector3::new(-377.8, gy + 0.85, -96.8),
                    ));
                }
                if st.capture_frame >= 10 {
                    Self::save_viewport_png(&dir, "07_people_overview.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            7 => {
                // World Shot 3: Ground-level hero closeup facing the smiling crowd front-on.
                if st.capture_frame == 1 {
                    let gy = st
                        .map
                        .height(PEOPLE_SHOWCASE_ANCHOR_XZ[0], PEOPLE_SHOWCASE_ANCHOR_XZ[1]);
                    st.camera.override_pose = Some((
                        Vector3::new(-367.2, gy + 1.60, -104.2),
                        Vector3::new(-377.6, gy + 0.96, -97.6),
                    ));
                }
                if st.capture_frame >= 10 {
                    Self::save_viewport_png(&dir, "08_people_closeup.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            _ => {
                godot_print!("ALL 8 PEOPLE VERIFICATION SCREENSHOTS CAPTURED!");
                let mut tree = host.get_tree();
                tree.quit();
            }
        }

        Self::step_simulation(
            st,
            dt,
            Vector3::ZERO,
            false,
            false,
            false,
            false,
            0.0,
            0.0,
            false,
            TrickInput::default(),
            host,
        );
    }

    fn step_capture_people_anim(st: &mut GameState, dt: f32, host: &Gd<Node3D>) {
        if !st.prewarm_done {
            return;
        }
        let dir = match st.capture_people_anim_dir.clone() {
            Some(d) => d,
            None => return,
        };
        st.capture_frame += 1;

        match st.capture_shot {
            0 => {
                // Studio Shot 1: 5-phase side-3/4 walk-cycle strip (OrchardFarmer + OfficeCommuter).
                if st.capture_frame == 1 {
                    if st.people_studio.is_none() {
                        let mut host_mut = host.clone();
                        st.people_studio = Some(PeopleStudioRig::new(&mut host_mut));
                        st.hud.layer.set_visible(false);
                        st.hud.set_map_visible(false);
                        st.ferret.body.set_visible(false);
                        st.camera.camera.set_fov(PEOPLE_STUDIO_FOV_DEG);
                    }
                    if let Some(rig) = &mut st.people_studio {
                        let pose = rig.stage_walk_cycle_strip(
                            PersonKind::OrchardFarmer,
                            st.npcs.skinned_person(PersonKind::OrchardFarmer),
                            PersonKind::OfficeCommuter,
                            st.npcs.skinned_person(PersonKind::OfficeCommuter),
                        );
                        st.camera.override_pose = Some(pose);
                    }
                }
                if st.capture_frame >= 8 {
                    Self::save_viewport_png(&dir, "01_walk_cycle_strip.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            1 => {
                // Studio Shot 2: Side-3/4 Jog (top row) and Panic Flee (bottom row).
                if st.capture_frame == 1 {
                    if let Some(rig) = &mut st.people_studio {
                        let jog_entries = [
                            (
                                PersonKind::TealJogger,
                                st.npcs.skinned_person(PersonKind::TealJogger),
                            ),
                            (
                                PersonKind::SkaterBoy,
                                st.npcs.skinned_person(PersonKind::SkaterBoy),
                            ),
                            (
                                PersonKind::ParkRanger,
                                st.npcs.skinned_person(PersonKind::ParkRanger),
                            ),
                        ];
                        let panic_entries = [
                            (
                                PersonKind::PoliceOfficer,
                                st.npcs.skinned_person(PersonKind::PoliceOfficer),
                            ),
                            (
                                PersonKind::YellowRaincoatGirl,
                                st.npcs.skinned_person(PersonKind::YellowRaincoatGirl),
                            ),
                            (
                                PersonKind::DinoOnesieKid,
                                st.npcs.skinned_person(PersonKind::DinoOnesieKid),
                            ),
                        ];
                        let pose = rig.stage_jog_and_panic_sheet(&jog_entries, &panic_entries);
                        st.camera.override_pose = Some(pose);
                    }
                }
                if st.capture_frame >= 8 {
                    Self::save_viewport_png(&dir, "02_jog_and_panic_poses.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            2 => {
                // Studio Shot 3: Front-facing 6 lively animated idle gestures + head look-at turns.
                if st.capture_frame == 1 {
                    if let Some(rig) = &mut st.people_studio {
                        let entries = [
                            (
                                PersonKind::GardenGrandma,
                                st.npcs.skinned_person(PersonKind::GardenGrandma),
                            ),
                            (
                                PersonKind::SuperheroCapeKid,
                                st.npcs.skinned_person(PersonKind::SuperheroCapeKid),
                            ),
                            (
                                PersonKind::VarsityJacketTeen,
                                st.npcs.skinned_person(PersonKind::VarsityJacketTeen),
                            ),
                            (
                                PersonKind::TeddyBearToddler,
                                st.npcs.skinned_person(PersonKind::TeddyBearToddler),
                            ),
                            (PersonKind::Chef, st.npcs.skinned_person(PersonKind::Chef)),
                            (
                                PersonKind::BraidsBookwormGirl,
                                st.npcs.skinned_person(PersonKind::BraidsBookwormGirl),
                            ),
                        ];
                        let pose = rig.stage_idle_gestures_sheet(&entries);
                        st.camera.override_pose = Some(pose);
                    }
                }
                if st.capture_frame >= 8 {
                    Self::save_viewport_png(&dir, "03_idle_gestures_and_waves.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            3 => {
                // Live World Shot 4: 30-person meadow showcase after 150 real simulation ticks
                // (2.5 s) with the ferret right in front of the crowd triggering head look-at.
                if st.capture_frame == 1 {
                    if let Some(rig) = st.people_studio.take() {
                        rig.shutdown();
                    }
                    st.camera.camera.set_fov(GAMEPLAY_FOV_DEG);
                    st.hud.layer.set_visible(false);
                    st.ferret.body.set_visible(true);
                    let fgy = st.map.height(-371.5, -95.5);
                    st.ferret
                        .teleport(Vector3::new(-371.5, fgy + 0.5, -95.5), -1.35);
                    let gy = st
                        .map
                        .height(PEOPLE_SHOWCASE_ANCHOR_XZ[0], PEOPLE_SHOWCASE_ANCHOR_XZ[1]);
                    st.camera.override_pose = Some((
                        Vector3::new(-366.8, gy + 1.65, -99.8),
                        Vector3::new(-376.5, gy + 0.92, -96.2),
                    ));
                }
                if st.capture_frame >= 150 {
                    Self::save_viewport_png(&dir, "04_ingame_animated_crowd.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            4 => {
                // Live World Shot 5: FountainSquare plaza after 180 real simulation ticks (3.0 s)
                // framing live rigged sidewalk/plaza pedestrians mid-stride.
                if st.capture_frame == 1 {
                    Self::teleport_to_landmark(st, LandmarkId::FountainSquare, true);
                    st.hud.layer.set_visible(false);
                    st.ferret.body.set_visible(true);
                }
                if st.capture_frame >= 170 {
                    let fpos = st.ferret.pos();
                    // Prefer an unobstructed sidewalk `PathPedestrian` actively mid-stride,
                    // falling back to any moving human NPC near the plaza.
                    let best = st
                        .npcs
                        .npcs
                        .iter()
                        .filter(|n| {
                            n.person_kind.is_some()
                                && n.ragdoll.is_none()
                                && n.smoothed_speed_mps >= 0.75
                                && matches!(n.owner, NpcOwner::PathPedestrian(_))
                        })
                        .min_by(|a, b| {
                            let da = (a.pos - fpos).length_squared();
                            let db = (b.pos - fpos).length_squared();
                            da.total_cmp(&db)
                        })
                        .or_else(|| {
                            st.npcs
                                .npcs
                                .iter()
                                .filter(|n| {
                                    n.person_kind.is_some()
                                        && n.ragdoll.is_none()
                                        && n.smoothed_speed_mps >= 0.45
                                })
                                .min_by(|a, b| {
                                    let da = (a.pos - fpos).length_squared();
                                    let db = (b.pos - fpos).length_squared();
                                    da.total_cmp(&db)
                                })
                        });
                    if let Some(target) = best {
                        let fwd = Vector3::new(target.yaw.sin(), 0.0, target.yaw.cos());
                        // Character right (-X) is (-cos(yaw), 0, sin(yaw)) for a clean 3/4 front-side angle.
                        let right = Vector3::new(-target.yaw.cos(), 0.0, target.yaw.sin());
                        let raw_cam =
                            target.pos + fwd * 3.8 + right * 2.4 + Vector3::new(0.0, 1.40, 0.0);
                        let min_y = st.map.height(raw_cam.x, raw_cam.z) + 1.0;
                        let cam_pos = Vector3::new(raw_cam.x, raw_cam.y.max(min_y), raw_cam.z);
                        let look_at = target.pos + Vector3::new(0.0, 0.90, 0.0);
                        st.camera.override_pose = Some((cam_pos, look_at));
                    } else {
                        let (origin, _) =
                            st.streamer.landmark_world_pose(LandmarkId::FountainSquare);
                        st.camera.override_pose = Some((
                            origin + Vector3::new(8.0, 3.2, 10.0),
                            origin + Vector3::new(0.0, 1.2, 0.0),
                        ));
                    }
                }
                if st.capture_frame >= 180 {
                    Self::save_viewport_png(&dir, "05_ingame_walking_pedestrians.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            _ => {
                godot_print!("ALL 5 PEOPLE ANIMATION VERIFICATION SCREENSHOTS CAPTURED!");
                let mut tree = host.get_tree();
                tree.quit();
            }
        }

        Self::step_simulation(
            st,
            dt,
            Vector3::ZERO,
            false,
            false,
            false,
            false,
            0.0,
            0.0,
            false,
            TrickInput::default(),
            host,
        );
    }

    fn step_capture_ferret(st: &mut GameState, dt: f32, host: &Gd<Node3D>) {
        if !st.prewarm_done {
            return;
        }
        let dir = match st.capture_ferret_dir.clone() {
            Some(d) => d,
            None => return,
        };
        st.capture_frame += 1;
        // Gate every shot on actual rendered GPU frames rather than physics ticks so
        // fast ticks never read back stale previous viewport images.
        let frames_drawn = godot::classes::Engine::singleton().get_frames_drawn() as u64;
        let drawn_since_stage = frames_drawn.saturating_sub(st.capture_start_frames_drawn);

        match st.capture_shot {
            0..=1 => {
                let sheet_idx = st.capture_shot;
                if st.capture_frame == 1 {
                    if st.ferret_studio.is_none() {
                        let mut host_mut = host.clone();
                        st.ferret_studio = Some(FerretStudioRig::new(&mut host_mut));
                        st.hud.layer.set_visible(false);
                        st.hud.set_map_visible(false);
                        st.ferret.body.set_visible(false);
                        st.camera.camera.set_fov(FERRET_STUDIO_FOV_DEG);
                    }
                    if let Some(rig) = &mut st.ferret_studio {
                        let pose = rig.stage_sheet(sheet_idx, &st.ferret.shared_assets);
                        st.camera.override_pose = Some(pose);
                    }
                    st.capture_start_frames_drawn = frames_drawn;
                } else if drawn_since_stage >= 4 {
                    let filename = format!("0{}_ferret_sheet{}.png", sheet_idx + 1, sheet_idx + 1);
                    Self::save_viewport_png(&dir, &filename, host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            2 => {
                if st.capture_frame == 1 {
                    if let Some(rig) = &mut st.ferret_studio {
                        let pose = rig.stage_face_closeup(&st.ferret.shared_assets);
                        st.camera.override_pose = Some(pose);
                    }
                    st.capture_start_frames_drawn = frames_drawn;
                } else if drawn_since_stage >= 4 {
                    Self::save_viewport_png(&dir, "03_ferret_face_closeup.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            3 => {
                if st.capture_frame == 1 {
                    if let Some(rig) = &mut st.ferret_studio {
                        let pose = rig.stage_motion_sheet(&st.ferret.shared_assets);
                        st.camera.override_pose = Some(pose);
                    }
                    st.capture_start_frames_drawn = frames_drawn;
                } else if drawn_since_stage >= 4 {
                    Self::save_viewport_png(&dir, "05_ferret_motion_sheet.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            4 => {
                // World hero close-up showing the live ferret in-world with its default gear!
                if st.capture_frame == 1 {
                    if let Some(rig) = st.ferret_studio.take() {
                        rig.shutdown();
                    }
                    st.camera.camera.set_fov(44.0);
                    st.hud.layer.set_visible(false);
                    st.ferret.body.set_visible(true);
                    // Step onto the open sunny orchard turf clear of the perimeter fence for hero portrait.
                    let base_pos = st.ferret.pos();
                    let open_x = base_pos.x - 4.5;
                    let open_z = base_pos.z - 3.5;
                    let open_y = st.map.height(open_x, open_z) + 0.15;
                    let open_pos = Vector3::new(open_x, open_y, open_z);
                    st.ferret.teleport(open_pos, 0.55);
                    let fwd = st.ferret.forward();
                    let right = Vector3::new(fwd.z, 0.0, -fwd.x).normalized();
                    st.camera.override_pose = Some((
                        open_pos + fwd * 1.45 + right * 0.95 + Vector3::new(0.0, 0.68, 0.0),
                        open_pos + Vector3::new(0.0, 0.36, 0.06),
                    ));
                    st.capture_start_frames_drawn = frames_drawn;
                } else if drawn_since_stage >= 6 {
                    Self::save_viewport_png(&dir, "04_ferret_ingame_gear.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            _ => {
                godot_print!("ALL 5 FERRET VERIFICATION SCREENSHOTS CAPTURED!");
                let mut tree = host.get_tree();
                tree.quit();
            }
        }

        Self::step_simulation(
            st,
            dt,
            Vector3::ZERO,
            false,
            false,
            false,
            false,
            0.0,
            0.0,
            false,
            TrickInput::default(),
            host,
        );
    }

    fn step_capture_bmx(st: &mut GameState, dt: f32, host: &Gd<Node3D>) {
        if !st.prewarm_done {
            return;
        }
        let dir = match st.capture_bmx_dir.clone() {
            Some(d) => d,
            None => return,
        };
        st.capture_frame += 1;

        let mut ti = TrickInput::default();
        match st.capture_shot {
            0 => {
                // Shot 1: Trick Scooter neutral riding close-up at Apple Orchard Market.
                if st.capture_frame == 1 {
                    st.hud.layer.set_visible(false);
                    st.hud.set_map_visible(false);
                    st.ferret.body.set_visible(true);
                    // Remove starter gear during close-up verification shots so bare-paw
                    // contact on grips, deck, and pedals is fully unobstructed.
                    for kind in [
                        GearKind::RedSoloCup,
                        GearKind::YellowRollerSkates,
                        GearKind::GoldenLadle,
                    ] {
                        if st.ferret.gear.is_equipped(kind) {
                            st.ferret.gear.toggle(kind);
                        }
                    }
                    st.ferret.refresh_gear_visuals();
                    st.camera.camera.set_fov(42.0);
                    Self::teleport_to_landmark(st, LandmarkId::AppleOrchardMarket, true);
                    if let Some(vidx) = st
                        .vehicles
                        .find_nearest_index_by_label(st.ferret.pos(), "Trick Scooter")
                    {
                        st.ferret.set_mounted_vehicle(Some(vidx));
                    }
                }
                ti.throttle = 0.65;
                if let Some(vidx) = st.ferret.mounted_vehicle_idx
                    && let Some(info) = st.vehicles.vehicle_debug_info(vidx)
                {
                    let (sy, cy) = info.rot.y.sin_cos();
                    let fwd = Vector3::new(sy, 0.0, cy);
                    let right = Vector3::new(-cy, 0.0, sy);
                    st.camera.override_pose = Some((
                        info.pos + fwd * 1.45 + right * 1.35 + Vector3::new(0.0, 0.66, 0.0),
                        info.pos + Vector3::new(0.0, 0.44, 0.02),
                    ));
                }
                if st.capture_frame >= 14 {
                    Self::save_viewport_png(&dir, "01_scooter_ride.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            1 => {
                // Shot 2: BMX Bike riding close-up showing paws on grips and feet on cycling pedals.
                if st.capture_frame == 1 {
                    st.camera.camera.set_fov(42.0);
                    Self::teleport_to_landmark(st, LandmarkId::AppleOrchardMarket, true);
                    if let Some(vidx) = st
                        .vehicles
                        .find_nearest_index_by_label(st.ferret.pos(), "BMX Bike")
                    {
                        st.ferret.set_mounted_vehicle(Some(vidx));
                    }
                }
                ti.throttle = 0.72;
                if let Some(vidx) = st.ferret.mounted_vehicle_idx
                    && let Some(info) = st.vehicles.vehicle_debug_info(vidx)
                {
                    let (sy, cy) = info.rot.y.sin_cos();
                    let fwd = Vector3::new(sy, 0.0, cy);
                    let right = Vector3::new(-cy, 0.0, sy);
                    st.camera.override_pose = Some((
                        info.pos + fwd * 1.55 + right * 1.48 + Vector3::new(0.0, 0.68, 0.0),
                        info.pos + Vector3::new(0.0, 0.48, 0.0),
                    ));
                }
                if st.capture_frame >= 18 {
                    Self::save_viewport_png(&dir, "02_bmx_ride.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            2 => {
                // Shot 3: Mid-air Trick Scooter tailwhip showing rear paws tucked clear of spinning deck.
                if st.capture_frame == 1 {
                    st.camera.camera.set_fov(46.0);
                    Self::teleport_to_landmark(st, LandmarkId::AppleOrchardMarket, true);
                    if let Some(vidx) = st
                        .vehicles
                        .find_nearest_index_by_label(st.ferret.pos(), "Trick Scooter")
                    {
                        st.ferret.set_mounted_vehicle(Some(vidx));
                    }
                }
                if st.capture_frame <= 18 {
                    ti.throttle = 0.90;
                    ti.hop_held = true;
                    ti.hop_just_pressed = st.capture_frame == 1;
                } else if st.capture_frame == 19 {
                    ti.throttle = 0.65;
                    ti.hop_just_released = true;
                } else if st.capture_frame == 25 {
                    ti.tailwhip_just_pressed = true;
                }
                if let Some(vidx) = st.ferret.mounted_vehicle_idx
                    && let Some(info) = st.vehicles.vehicle_debug_info(vidx)
                {
                    let (sy, cy) = info.rot.y.sin_cos();
                    let fwd = Vector3::new(sy, 0.0, cy);
                    let right = Vector3::new(-cy, 0.0, sy);
                    st.camera.override_pose = Some((
                        info.pos + fwd * 1.65 + right * 1.75 + Vector3::new(0.0, 0.56, 0.0),
                        info.pos + Vector3::new(0.0, 0.44, 0.0),
                    ));
                }
                if st.capture_frame >= 34 {
                    Self::save_viewport_png(&dir, "03_scooter_tailwhip.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            3 => {
                // Shot 4: Suburban Skate Park mid-air BMX Superman trick above the deck/funbox.
                if st.capture_frame == 1 {
                    st.camera.camera.set_fov(48.0);
                    Self::teleport_to_landmark(st, LandmarkId::SuburbanSkatePark, true);
                    if let Some(vidx) = st
                        .vehicles
                        .find_nearest_index_by_label(st.ferret.pos(), "BMX Bike")
                    {
                        st.ferret.set_mounted_vehicle(Some(vidx));
                    }
                }
                if st.capture_frame <= 20 {
                    ti.throttle = 1.0;
                    ti.sprint_boost = true;
                    ti.hop_held = true;
                    ti.hop_just_pressed = st.capture_frame == 1;
                } else if st.capture_frame == 21 {
                    ti.throttle = 0.80;
                    ti.hop_just_released = true;
                } else {
                    ti.manual_or_style_held = true;
                }
                if let Some(vidx) = st.ferret.mounted_vehicle_idx
                    && let Some(info) = st.vehicles.vehicle_debug_info(vidx)
                {
                    let (sy, cy) = info.rot.y.sin_cos();
                    let fwd = Vector3::new(sy, 0.0, cy);
                    let right = Vector3::new(-cy, 0.0, sy);
                    st.camera.override_pose = Some((
                        info.pos + fwd * 2.15 + right * 1.95 + Vector3::new(0.0, 0.58, 0.0),
                        info.pos + Vector3::new(0.0, 0.48, -0.05),
                    ));
                }
                if st.capture_frame >= 38 {
                    Self::save_viewport_png(&dir, "04_bmx_trick_skatepark.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            _ => {
                godot_print!("ALL 4 BMX/SCOOTER VERIFICATION SCREENSHOTS CAPTURED!");
                let mut tree = host.get_tree();
                tree.quit();
            }
        }

        Self::step_simulation(
            st,
            dt,
            Vector3::ZERO,
            false,
            false,
            false,
            false,
            ti.throttle,
            ti.steer,
            false,
            ti,
            host,
        );
    }

    fn step_capture_wardrobe(st: &mut GameState, host: &Gd<Node3D>) {
        let Some(dir) = st.capture_wardrobe_dir.clone() else {
            return;
        };
        Self::step_capture_wardrobe_shots(
            st,
            host,
            &dir,
            &WARDROBE_CAPTURE_SHOTS,
            "WARDROBE PREVIEW",
        );
    }

    fn step_capture_pack4(st: &mut GameState, host: &Gd<Node3D>) {
        let Some(dir) = st.capture_pack4_dir.clone() else {
            return;
        };
        Self::step_capture_wardrobe_shots(st, host, &dir, &PACK4_CAPTURE_SHOTS, "PACK 4 SHOWCASE");
    }

    fn step_capture_wardrobe_shots(
        st: &mut GameState,
        host: &Gd<Node3D>,
        dir: &str,
        shots: &[(GearKind, &str)],
        label: &str,
    ) {
        if !st.prewarm_done {
            return;
        }
        st.capture_frame += 1;

        if st.capture_shot >= shots.len() {
            godot_print!("ALL {} {label} SCREENSHOTS CAPTURED!", shots.len());
            let mut tree = host.get_tree();
            tree.quit();
            return;
        }

        let (kind, filename) = shots[st.capture_shot];
        if st.capture_frame == 1 {
            if st.capture_shot == 0 {
                st.hud.layer.set_visible(true);
                st.hud.set_map_visible(false);
                st.activity_journal.set_visible(false);
                st.controls_menu.set_visible(false, &st.input);
                st.wardrobe.set_visible(true, &st.ferret.gear, &st.input);
            }
            st.wardrobe.select_kind(kind, &st.ferret.gear);
            let step_dt = 1.0_f32 / 60.0;
            let steps = (WARDROBE_CAPTURE_PREVIEW_SECS / step_dt).round() as usize;
            for _ in 0..steps {
                if st
                    .wardrobe
                    .step_and_poll(step_dt, &st.ferret.gear, &st.input)
                    .is_some()
                {}
            }
            st.capture_render_frames = 0;
        }

        if st.capture_render_frames >= WARDROBE_CAPTURE_RENDER_FRAMES && st.capture_frame >= 5 {
            Self::save_viewport_png(dir, filename, host);
            st.capture_shot += 1;
            st.capture_frame = 0;
        }
    }
}

/// Returns `true` for durable story milestones that should trigger a disk autosave.
/// Transient PA lines, camera beats, and sub-beat transitions skip synchronous disk I/O.
#[inline]
const fn is_autosave_milestone(event: &StoryEvent) -> bool {
    matches!(
        event,
        StoryEvent::EpisodeCompleted(_)
            | StoryEvent::ShinyCollected(_)
            | StoryEvent::HoardDenStageAdvanced(_)
            | StoryEvent::BiomeShifted { .. }
            | StoryEvent::SecretRelicNod(_)
            | StoryEvent::DomeConsoleShattered
            | StoryEvent::PostGameStarted
    )
}

/// Replaces a leading hardcoded `"[E]"` prompt prefix with the active device's live `Interact` badge.
fn replace_leading_interact_badge(buf: &mut String, input: &InputManager) {
    if !buf.starts_with("[E]") {
        return;
    }
    if input.active_device() == InputDeviceKind::KeyboardMouse
        && input.profile.binding_label_kbm(GameAction::Interact) == "E"
    {
        return;
    }
    let mut badge = String::with_capacity(12);
    input.write_badge(GameAction::Interact, &mut badge);
    if badge != "[E]" && !badge.is_empty() {
        buf.replace_range(0..3, &badge);
    }
}

/// Compute smooth perimeter speed-line intensity (`0.0..=1.0`) for `screen_fx.gdshader`.
///
/// Always returns `0.0` while any modal menu/wardrobe overlay is open or during calm movement.
fn compute_screen_speed_lines(
    horiz_speed_mps: f32,
    boost_ability_active: bool,
    modal_open: bool,
) -> f32 {
    if modal_open {
        return 0.0;
    }
    let speed_safe = if horiz_speed_mps.is_finite() {
        horiz_speed_mps.max(0.0)
    } else {
        0.0
    };
    let ramp = ((speed_safe - SPEED_LINES_MIN_MPS) / (SPEED_LINES_MAX_MPS - SPEED_LINES_MIN_MPS))
        .clamp(0.0, 1.0);
    let boost = if boost_ability_active {
        SPEED_LINES_BOOST_FLOOR
    } else {
        0.0
    };
    ramp.max(boost).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_speed_lines_ramps_with_speed_boost_and_clears_in_modals() {
        assert_eq!(compute_screen_speed_lines(12.0, false, false), 0.0);
        assert_eq!(compute_screen_speed_lines(40.0, true, true), 0.0);
        assert_eq!(compute_screen_speed_lines(f32::NAN, false, false), 0.0);

        let mid = compute_screen_speed_lines(20.2, false, false);
        assert!(
            (mid - 0.5).abs() < 1e-3,
            "expected ~0.5 mid speed lines, got {mid}"
        );
        assert!((compute_screen_speed_lines(50.0, false, false) - 1.0).abs() < 1e-5);
        assert!(
            (compute_screen_speed_lines(8.0, true, false) - SPEED_LINES_BOOST_FLOOR).abs() < 1e-5
        );
    }

    #[test]
    fn autosave_milestone_filter_gates_transient_story_events() {
        assert!(is_autosave_milestone(&StoryEvent::EpisodeCompleted(EpisodeId::Ep1)));
        assert!(is_autosave_milestone(&StoryEvent::ShinyCollected(ShinyKind::CrackedTeacup)));
        assert!(is_autosave_milestone(&StoryEvent::HoardDenStageAdvanced(2)));
        assert!(is_autosave_milestone(&StoryEvent::DomeConsoleShattered));
        assert!(is_autosave_milestone(&StoryEvent::PostGameStarted));
        assert!(!is_autosave_milestone(&StoryEvent::PaLineQueued(PaLineId::Line1)));
        assert!(!is_autosave_milestone(&StoryEvent::CameraBeatRequested(
            CameraBeatKind::DenTreehouseReveal
        )));
        assert!(!is_autosave_milestone(&StoryEvent::ClimaxBeatEntered(ClimaxBeat::Beat2)));
    }

    #[test]
    fn root_node_and_game_state_stay_compact_for_mobile_stacks() {
        assert!(
            std::mem::size_of::<FrizzyFoeGame>() <= 64,
            "FrizzyFoeGame must stay tiny on the stack (got {} B)",
            std::mem::size_of::<FrizzyFoeGame>()
        );
        assert!(
            std::mem::size_of::<GameState>() <= 16_384,
            "GameState must stay compact for mobile threads (got {} B)",
            std::mem::size_of::<GameState>()
        );
    }
}
