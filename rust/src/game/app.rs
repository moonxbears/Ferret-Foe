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
use crate::game::hud::MapNavAction;
use crate::game::input::{
    CaptureOutcome, ControllerFamily, ControllerPreset, GameAction, GamepadBinding,
    InputDeviceKind, InputManager, PadButton,
};
use crate::game::manager::ToastMessage;
use crate::game::music::MUSIC_BUS_NAME;
use crate::game::pa_system::PA_BUS_NAME;
use crate::game::story::{
    CameraBeatKind, ClimaxBeat, EPISODE_COUNT, EpisodeId, PaLineId, ShinyKind, StoryEvent,
    StoryPhase,
};
use crate::game::{
    AbilityWorldVfx, ActivityJournal, ActivityTracker, AudioBank, ChaosManager, ControlsMenu,
    ControlsMenuAction, HudController, JournalAction, MusicController, PaSystem, SfxKind,
    StoryCliOpts, StoryRuntime, VfxShaderPalette, WardrobeAction, WardrobeOverlay,
    compute_world_activities,
};
use crate::physics::people::studio::{
    PEOPLE_SHEET_FILENAMES, PEOPLE_STUDIO_FOV_DEG, PeopleStudioRig,
};
use crate::physics::people::animation::StoryActKind;
use crate::physics::people::{SkinnedPersonMesh, spawn_skinned_person_node};
use crate::physics::props::{PropTetherResult, story_shiny_from_prop_kind};
use crate::physics::ragdoll_npc::{NpcOwner, PEOPLE_SHOWCASE_ANCHOR_XZ, StoryLocalId};
use crate::physics::tuning::{NPC_BITE_RADIUS_M, PROP_BITE_RADIUS_M, compute_npc_throw_vel};
use crate::physics::vehicles::{RailScheduleState, VehicleStepResult};
use crate::physics::vehicles::studio::{GAMEPLAY_FOV_DEG, STUDIO_FOV_DEG, VehicleStudioRig};
use crate::physics::vehicles::tricks::TrickInput;
use crate::physics::time_freeze::combine_world_time_scales;
use crate::physics::{
    CleaningBotPool, DeferredTimeStopQueue, DogAnimClip, NpcWorld, PersonKind, PersonMaterialSet,
    PropWorld, RoadVehicleKind, StrayDogController, VehicleMaterialSet, VehicleWorld,
};
use crate::player::ferret::physics::{BiteTargetChoice, select_bite_target};
use crate::player::ferret::{
    FERRET_STUDIO_FOV_DEG, FerretSharedAssets, FerretStoryAnim, FerretStudioRig,
};
use crate::player::gear::GearKind;
use crate::player::{CameraBeatRequest, DirectorMode, FerretAgent, OrbitCamera};
use crate::world::activity_nodes::ActivityWorld;
use crate::world::builders::megalopolis::{
    DOME_INTAKE_VENT_LOCAL_M, DOME_RING_ENTRY_LOCAL_M, DOME_VENT_AABS_LOCAL_M,
    LIGHTHOUSE_VENT_AABS_LOCAL_M,
};
use crate::world::builders::urban::MUSEUM_VENT_AABS_LOCAL_M;
use crate::world::builders::{GagKind, PropKind, local_to_world};
use crate::world::caves::geometry::{CaveGagKind, CaveGagSpec};
use crate::world::caves::registry::{SECRET_SITES, SecretSiteId};
use crate::world::grass_field::GrassField;
use crate::world::map::RailLoopId;
use crate::world::materials::MaterialKey;
use crate::world::story_decals::{make_story_decal_material, make_story_sticker_material};
use crate::world::story_overlay::{
    Ep1LookoutPoints, Ep2PerfectionPoints, Ep3MuseumPoints, Ep4MegalopolisPoints,
    StoryWorldOverlay, episode_for_landmark,
};
use crate::world::climax_dome::CLIMAX_DOME_BOT_COUNT;
use crate::world::{
    self, ClimaxDomeController, IslandMap, LANDMARKS, LandmarkId, MAIN_HOARD_DEN_XZ_M,
    MainHoardDenController, MaterialPalette, MeshCache, UnderwaterController, WaterBodyKind,
    WorldStreamer,
};
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::input::MouseMode;
use godot::classes::light_3d::Param as LightParam;
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::reflection_probe::{AmbientMode, UpdateMode as ProbeUpdateMode};
use godot::classes::viewport::DebugDraw;
use godot::classes::{
    ArrayMesh, AudioEffectLowPassFilter, AudioServer, BoxMesh, Camera3D, Input, InputEvent,
    InputEventKey, InputEventMouseButton, InputEventMouseMotion, Material, Mesh, MeshInstance3D,
    MultiMesh, MultiMeshInstance3D, Node, Node3D, OmniLight3D, Os, ReflectionProbe,
    RenderingServer,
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
const TACKLE_SPRINT_SPEED_MPS: f32 = 15.5;
const TACKLE_RADIUS_M: f32 = 1.8;
const TACKLE_COOLDOWN_SECS: f32 = 0.35;
const PROP_CARRY_FWD_M: f32 = 1.1;
const PROP_CARRY_UP_M: f32 = 0.55;
const DISMOUNT_VEL_INHERIT: f32 = 0.65;
const DISMOUNT_UP_VEL_MPS: f32 = 6.5;
const DISMOUNT_SIDE_VEL_MPS: f32 = 4.0;
const WALL_CRASH_SHAKE_SCALE: f32 = 0.025;
const SPEED_LINES_MIN_MPS: f32 = 16.5;
const SPEED_LINES_MAX_MPS: f32 = 34.0;
const SPEED_LINES_BOOST_FLOOR: f32 = 0.45;
const WALL_CRASH_SHAKE_MIN: f32 = 0.20;
const WALL_CRASH_SHAKE_MAX: f32 = 0.65;
const BEACON_INTERACT_RADIUS_M: f32 = 5.5;
const TELEPORT_GROUND_OFFSET_Y_M: f32 = 0.85;
const TELEPORT_MIN_DRY_Y_M: f32 = world::SEA_LEVEL + 0.8;
const AIRTIME_WATER_CLEARANCE_M: f32 = 0.15;
const AIRTIME_RAGDOLL_CLEARANCE_M: f32 = 0.45;
const MAX_VEHICLE_STEP_DIST_M: f32 = 50.0;
/// Number of `process()` ticks to keep the startup shader prewarm cluster alive (`>= 5` rendered frames)
/// so the real landing scene's directional shadow pass and interior probe/light settle before recording.
const PREWARM_PROCESS_TICKS: u32 = 8;
const PREWARM_CLUSTER_SCALE: f32 = 0.004;
const PREWARM_FORWARD_DIST_M: f32 = 1.2;
const PREWARM_GRID_COLS: usize = 15;
const PREWARM_GRID_STEP_LOCAL: f32 = 1.1;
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
    audio: AudioBank,
    chaos: ChaosManager,
    activities: ActivityTracker,
    activity_world: ActivityWorld,
    streamer: WorldStreamer,
    grass_field: GrassField,
    underwater: UnderwaterController,
    ferret: FerretAgent,
    camera: OrbitCamera,
    props: PropWorld,
    npcs: NpcWorld,
    stray_dog: StrayDogController,
    stray_dog_node: Option<Gd<Node3D>>,
    cleaning_bots: CleaningBotPool,
    vehicles: VehicleWorld,
    hud: HudController,
    activity_journal: ActivityJournal,
    wardrobe: WardrobeOverlay,
    controls_menu: ControlsMenu,
    input: InputManager,
    story: StoryRuntime,
    story_overlay: StoryWorldOverlay,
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
    ability_vfx: AbilityWorldVfx,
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
    nearest_landmark: LandmarkId,
    active_landmark: Option<LandmarkId>,
    nearest_dist_m: f32,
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

        let map = Arc::new(IslandMap::new());
        let mats = match MaterialPalette::load_from_assets() {
            Ok(m) => m,
            Err(err) => {
                godot_error!("Frizzy Foe failed to load baked materials: {err}");
                return;
            }
        };
        let mesh_cache = MeshCache::new();
        let shader_globals = ShaderGlobalNames::new();
        Self::apply_initial_shader_globals(&shader_globals);

        let mut root_n3d = self.to_gd().upcast::<Node3D>();
        let mut root_node = self.to_gd().upcast::<Node>();

        let mut audio = AudioBank::new(&mut root_node);
        let mut music = MusicController::new(&mut root_node);
        let mut pa_system = PaSystem::new(&mut root_node);
        let mut chaos = ChaosManager::new();
        let mut activities = ActivityTracker::new(compute_world_activities(&map));
        let mut streamer = match WorldStreamer::attach(&root_n3d, Arc::clone(&map)) {
            Ok(s) => s,
            Err(err) => {
                godot_error!("Frizzy Foe failed to attach baked IslandWorld: {err}");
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
        let mut props = PropWorld::new();
        let mut npcs = NpcWorld::new(&mut root_n3d, &mats, &mesh_cache);
        npcs.init_world_pedestrians(&map);
        npcs.spawn_showcase_cast(&map);
        let mut stray_dog = StrayDogController::mount(&mut root_n3d, &mats, &mesh_cache);
        let stray_dog_node = root_n3d
            .get_node_or_null("StrayDog")
            .and_then(|n| n.try_cast::<Node3D>().ok());
        let mut cleaning_bots = CleaningBotPool::mount(&mut root_n3d, &mats, &mesh_cache);
        let mut vehicles = VehicleWorld::new(&mut root_n3d, &map, &mats, &mesh_cache);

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
        let mut ferret = FerretAgent::new(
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
            Ok(h) => h,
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
                streamer.shutdown();
                stray_dog.shutdown();
                cleaning_bots.shutdown();
                npcs.shutdown();
                vehicles.shutdown();
                return;
            }
        };
        let activity_journal = ActivityJournal::new(&mut hud.layer, activities.layout());
        let wardrobe = WardrobeOverlay::new(
            &mut hud.layer,
            &ferret.shared_assets,
            &mats,
            &mesh_cache,
            &vfx_shaders,
        );
        let controls_menu = ControlsMenu::new(&mut hud.layer);
        let input = InputManager::new_loading_config();
        let ability_vfx = AbilityWorldVfx::new(&mut root_n3d, &mats, &mesh_cache, &vfx_shaders);
        let debug_overlay = DebugOverlay::new(&mut root_node);
        let perf_collector = PerfCollector::new();
        let perf_budgets = PerfBudgets::default();
        let perf_history = PerfHistory::new();
        let bench_runner = bench_dir.map(|dir| PerfBenchRunner::new(dir, perf_budgets));

        // Activate nearby static landmarks' scene-owned props, NPCs, gags, hoard dens, spinners, and interior lighting.
        let mut active_cave_gags: HashMap<SecretSiteId, Vec<CaveGagSpec>> = HashMap::new();
        let ev = streamer.update(start_pos, false);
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
        let story = StoryRuntime::new(story_cli, automated_run);
        camera.set_automated_run(automated_run);
        camera.set_skip_cinematics(story.state().skip_cinematics);
        let mut story_overlay = StoryWorldOverlay::mount(&mut root_n3d, story.biome_moods());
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
        if !automated_run {
            audio.play(SfxKind::LandmarkFanfare, 0.0, -6.0);
        }

        // Guard startup shader pre-warmer behind live RenderingDevice so --headless stays clean.
        let (prewarm_node, prewarm_done) = if perf_collector.has_rendering_device() {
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
            let sample_road_mesh = vehicles.road_vehicle_mesh(RoadVehicleKind::CompactBlueSedan);
            let sample_skinned_person = npcs.skinned_person(PersonKind::OrchardFarmer);
            let mut node = Self::spawn_shader_prewarm_cluster(
                &mut root_n3d,
                &mats,
                vehicles.material_set(),
                npcs.person_material_set(),
                &ferret.shared_assets,
                &activity_prewarm,
                grass_prewarm_mesh,
                &grass_prewarm_mats,
                sample_road_mesh,
                sample_skinned_person,
                &mesh_cache,
                &vfx_shaders,
            );
            Self::position_prewarm_in_front_of_camera(&mut node, &camera.camera);
            (Some(node), false)
        } else {
            (None, true)
        };

        let bstats = streamer.building_stream_stats();
        godot_print!(
            "Frizzy Foe ready! Chunks={} Landmarks={} Bldgs={}/{} Floors={}/{} Cache={} Lights={} Props={} Npcs={} Traffic={} WorldPeds={} GpuTelemetry={} PrewarmActive={}",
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
            !prewarm_done
        );

        self.state = Some(GameState {
            map,
            shader_globals,
            audio,
            chaos,
            activities,
            activity_world,
            streamer,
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
        });
        if let Some(st) = &mut self.state {
            Self::sync_story_bots(st, start_pos);
        }
    }

    fn exit_tree(&mut self) {
        if let Some(st) = &mut self.state {
            st.perf_collector.set_measure_render_time(None, false);
            if let Some(mut node) = st.prewarm_node.take()
                && node.is_instance_valid()
            {
                node.queue_free();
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
            st.wardrobe.shutdown();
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
        if let Ok(mm) = event.clone().try_cast::<InputEventMouseMotion>() {
            if !modal_open && Input::singleton().get_mouse_mode() == MouseMode::CAPTURED {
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
            if mb.is_pressed() && mb.get_button_index() == MouseButton::LEFT && !modal_open {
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
        let viewport = self.to_gd().get_viewport();
        let viewport_rid = viewport.as_ref().map(|vp| vp.get_viewport_rid());
        let active_cam_opt = viewport.and_then(|vp| vp.get_camera_3d());
        let Some(st) = &mut self.state else { return };
        let dt_secs = delta.clamp(0.0001, 0.25);
        st.last_render_delta_secs = dt_secs as f32;
        let combined_world_scale = combine_world_time_scales(
            st.ferret.ability_state.world_time_scale(),
            st.camera.director_story_time_scale(),
        );
        st.world_secs += dt_secs * f64::from(combined_world_scale);

        Self::update_dynamic_shader_globals(&st.shader_globals, st.world_secs);

        if !st.prewarm_done {
            Self::step_shader_prewarm(st, viewport_rid);
            st.last_timings.process_ms = proc_start.elapsed().as_secs_f32() * MS_PER_SEC_F32;
            return;
        }
        if st.capture_dir.is_some()
            || st.capture_wardrobe_dir.is_some()
            || st.capture_pack4_dir.is_some()
        {
            st.capture_render_frames = st.capture_render_frames.saturating_add(1);
        }

        // Distance-culled 3D activity markers, checkpoint gates & floating race arrow.
        let hud_t0 = Instant::now();
        let fpos = st.ferret.pos();
        let visual_cam_speed_mps = if st.ferret.mounted_vehicle_idx.is_some() {
            st.last_rider_vel.length()
        } else {
            st.ferret.live_velocity().length()
        };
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

        // Canonical remappable input polling + UI navigation pulses.
        let snap = st.input.step_physics(dt);
        let ui_nav = st.input.poll_ui_nav(dt, &snap);

        if !st.input.is_capturing() {
            // Toggle Controls & Remapping menu ([K / F1 / Start]) — mutually exclusive with other modals
            if snap.just_pressed(GameAction::ToggleControls) {
                let show = !st.controls_menu.is_visible();
                Self::set_controls_menu_visible(st, show);
            }
            // Toggle Master Map ([M / Back]) — mutually exclusive with other modals
            if snap.just_pressed(GameAction::ToggleMap) {
                let show = !st.hud.map_visible;
                if show {
                    Self::close_all_modals(st);
                }
                st.hud.set_map_visible(show);
                Self::sync_mouse_capture(show);
            }
            // Toggle Activities, Challenges & Tasks Journal ([J / D-Down])
            if snap.just_pressed(GameAction::ToggleJournal) {
                let show = !st.activity_journal.is_visible();
                if show {
                    Self::close_all_modals(st);
                }
                st.activity_journal.set_visible(show);
                if show {
                    st.activity_journal.refresh(&st.activities, &st.input);
                }
                Self::sync_mouse_capture(show);
            }
            // Toggle Wearables Library & Live Ability Studio ([I / D-Up])
            if snap.just_pressed(GameAction::ToggleWardrobe) {
                let show = !st.wardrobe.is_visible();
                if show {
                    Self::close_all_modals(st);
                }
                st.wardrobe.set_visible(show, &st.ferret.gear, &st.input);
                Self::sync_mouse_capture(show);
            }

            // Route keyboard/gamepad UI navigation to the active modal, else handle Pause/Back.
            if st.controls_menu.is_visible() {
                if let Some(action) = st.controls_menu.handle_nav(&ui_nav, &mut st.input) {
                    Self::apply_controls_menu_action(st, action);
                } else if snap.just_pressed(GameAction::PauseBack) {
                    Self::set_controls_menu_visible(st, false);
                }
            } else if st.wardrobe.is_visible() {
                if let Some(action) = st.wardrobe.handle_nav(&ui_nav, &st.ferret.gear) {
                    Self::apply_wardrobe_action(st, action);
                }
            } else if st.activity_journal.is_visible() {
                if let Some(action) = st.activity_journal.handle_nav(&ui_nav) {
                    Self::apply_journal_action(st, action);
                }
            } else if st.hud.map_visible {
                if let Some(action) = st.hud.handle_map_nav(&ui_nav) {
                    match action {
                        MapNavAction::Teleport(lm) => {
                            st.pending_teleport = Some(lm);
                            st.hud.set_map_visible(false);
                            Self::sync_mouse_capture(false);
                        }
                        MapNavAction::TeleportPos(pos) => {
                            st.pending_teleport_pos = Some(pos);
                            st.hud.set_map_visible(false);
                            Self::sync_mouse_capture(false);
                        }
                        MapNavAction::Close => {
                            st.hud.set_map_visible(false);
                            Self::sync_mouse_capture(false);
                        }
                    }
                }
            } else if snap.just_pressed(GameAction::PauseBack)
                && st.input.active_device() == InputDeviceKind::KeyboardMouse
            {
                let cur = Input::singleton().get_mouse_mode();
                Input::singleton().set_mouse_mode(if cur == MouseMode::CAPTURED {
                    MouseMode::VISIBLE
                } else {
                    MouseMode::CAPTURED
                });
            }
        }

        // Cancel active Timed Challenge or Sprint Race
        if !st.input.is_capturing()
            && !Self::is_modal_open(st)
            && snap.just_pressed(GameAction::CancelEvent)
            && st.activities.cancel_active().is_some()
        {
            Self::process_activity_notifications(st);
        }

        if let Some(map_action) = st.hud.poll_map_click() {
            match map_action {
                MapNavAction::Teleport(lm) => st.pending_teleport = Some(lm),
                MapNavAction::TeleportPos(pos) => st.pending_teleport_pos = Some(pos),
                MapNavAction::Close => {}
            }
            st.hud.set_map_visible(false);
            Self::sync_mouse_capture(false);
        }
        if let Some(action) = st.activity_journal.poll_actions() {
            Self::apply_journal_action(st, action);
        }
        if let Some(lm) = st.pending_teleport.take() {
            Self::teleport_to_landmark(st, lm, false);
        }
        if let Some(pos) = st.pending_teleport_pos.take() {
            Self::teleport_to_exact_or_dry_pos(st, pos);
        }

        let modal_open = Self::is_modal_open(st) || st.input.is_capturing();

        // Gear hotkeys [1]-[7]
        if !modal_open {
            let gear_edges = st.input.poll_gear_hotkeys();
            for (gi, &pressed) in gear_edges.iter().enumerate().take(GEAR_HOTKEY_COUNT) {
                if pressed && let Some(&gk) = GearKind::ALL.get(gi) {
                    st.ferret.gear.toggle(gk);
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
                    Self::clear_grabs(st);
                    let fwd = st.ferret.forward();
                    st.ferret
                        .enter_ragdoll(fwd * 8.0 + Vector3::new(0.0, 5.5, 0.0));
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
            Self::clear_grabs(st);
            st.ferret.enter_ragdoll(Vector3::new(vx, vy, vz));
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
        };
        let family_str = match st.input.resolved_family() {
            ControllerFamily::Xbox => "Xbox",
            ControllerFamily::PlayStation => "PlayStation",
            ControllerFamily::Nintendo => "Nintendo",
            ControllerFamily::Generic => "Generic",
        };
        let dev = st.input.active_device();
        let fam = st.input.resolved_family();
        dict.set("active_device", device_str);
        dict.set("controller_name", st.input.connected_controller_name());
        dict.set("controller_family", family_str);
        dict.set("has_controller", st.input.has_connected_controller());
        dict.set("preset", st.input.profile.active_preset.id());
        dict.set("controls_menu_visible", st.controls_menu.is_visible());
        dict.set("map_visible", st.hud.map_visible);
        dict.set("journal_visible", st.activity_journal.is_visible());
        dict.set("wardrobe_visible", st.wardrobe.is_visible());
        dict.set("is_capturing", st.input.is_capturing());
        dict.set("display_revision", st.input.display_revision() as i64);
        dict.set("camera_yaw", st.camera.yaw as f64);
        dict.set("camera_distance", st.camera.distance as f64);
        dict.set("selected_landmark", st.hud.selected_landmark().slug());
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
        dict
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
        for event in st.story.drain_events() {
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

    fn prewarm_grid_pos(idx: usize, row_center: f32) -> Vector3 {
        let col = (idx % PREWARM_GRID_COLS) as f32 - (PREWARM_GRID_COLS as f32 - 1.0) * 0.5;
        let row = (idx / PREWARM_GRID_COLS) as f32 - row_center;
        Vector3::new(
            col * PREWARM_GRID_STEP_LOCAL,
            row * PREWARM_GRID_STEP_LOCAL,
            0.0,
        )
    }

    fn add_prewarm_mesh(
        parent: &mut Gd<Node3D>,
        mesh: &Gd<Mesh>,
        mat: Gd<Material>,
        cast_shadow: bool,
        row_center: f32,
        slot_idx: &mut usize,
    ) {
        let mut mi = MeshInstance3D::new_alloc();
        mi.set_mesh(mesh);
        mi.set_material_override(&mat);
        mi.set_position(Self::prewarm_grid_pos(*slot_idx, row_center));
        *slot_idx += 1;
        if !cast_shadow {
            mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        }
        parent.add_child(&mi);
    }

    #[allow(clippy::too_many_arguments)]
    fn add_prewarm_multimesh(
        parent: &mut Gd<Node3D>,
        mesh: &Gd<ArrayMesh>,
        mat: Gd<Material>,
        cast_shadow: bool,
        use_colors: bool,
        use_custom_data: bool,
        row_center: f32,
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
        mmi.set_position(Self::prewarm_grid_pos(*slot_idx, row_center));
        *slot_idx += 1;
        if !cast_shadow {
            mmi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        }
        parent.add_child(&mmi);
    }

    #[allow(clippy::too_many_arguments)]
    fn spawn_shader_prewarm_cluster(
        parent: &mut Gd<Node3D>,
        mats: &MaterialPalette,
        vehicle_mats: &VehicleMaterialSet,
        person_mats: &PersonMaterialSet,
        ferret_assets: &FerretSharedAssets,
        activity_mats: &[Gd<Material>],
        grass_mesh: &Gd<ArrayMesh>,
        grass_mats: &[Gd<Material>],
        sample_road_mesh: &Gd<ArrayMesh>,
        sample_skinned_person: &SkinnedPersonMesh,
        mesh_cache: &MeshCache,
        vfx_shaders: &VfxShaderPalette,
    ) -> Gd<Node3D> {
        let mut cluster = Node3D::new_alloc();
        cluster.set_name("ShaderPrewarmCluster");
        cluster.set_scale(Vector3::splat(PREWARM_CLUSTER_SCALE));
        let mut slot_idx = 0usize;
        let vehicle_prewarm = vehicle_mats.materials_for_prewarm();
        let person_prewarm = person_mats.materials_for_prewarm();
        let ferret_prewarm = ferret_assets.materials_for_prewarm();
        let vfx_prewarm = vfx_shaders.materials_for_prewarm();
        let total_slots = 6
            + 3
            + 2
            + 2
            + grass_mats.len()
            + vfx_prewarm.len()
            + 1
            + vehicle_prewarm.len() * 3
            + person_prewarm.len() * 2
            + ferret_prewarm.len()
            + activity_mats.len() * 2
            + MaterialKey::COUNT * 2
            + 2;
        let row_center = (total_slots.div_ceil(PREWARM_GRID_COLS) as f32 - 1.0) * 0.5;
        let box_unit_mesh = mesh_cache.box_unit.clone().upcast::<Mesh>();
        let tree_pine_mesh = mesh_cache.tree_pine.clone().upcast::<Mesh>();
        let trophy_mesh = mesh_cache.golden_ferret_trophy.clone().upcast::<Mesh>();
        let golf_cart_mesh = mesh_cache.vehicle_golf_cart.clone().upcast::<Mesh>();
        let road_vehicle_mesh = sample_road_mesh.clone().upcast::<Mesh>();
        let person_mesh = sample_skinned_person.mesh.clone().upcast::<Mesh>();
        let prim_box = BoxMesh::new_gd().upcast::<Mesh>();

        // Canonical ShaderMaterials matching baked static scene layers.
        Self::add_prewarm_mesh(
            &mut cluster,
            &box_unit_mesh,
            mats.terrain.clone().upcast(),
            true,
            row_center,
            &mut slot_idx,
        );
        Self::add_prewarm_mesh(
            &mut cluster,
            &box_unit_mesh,
            mats.water_ocean.clone().upcast(),
            false,
            row_center,
            &mut slot_idx,
        );
        Self::add_prewarm_mesh(
            &mut cluster,
            &box_unit_mesh,
            mats.water_river.clone().upcast(),
            false,
            row_center,
            &mut slot_idx,
        );
        Self::add_prewarm_mesh(
            &mut cluster,
            &box_unit_mesh,
            mats.water_waterfall.clone().upcast(),
            false,
            row_center,
            &mut slot_idx,
        );
        Self::add_prewarm_mesh(
            &mut cluster,
            &box_unit_mesh,
            mats.water_pool.clone().upcast(),
            false,
            row_center,
            &mut slot_idx,
        );
        Self::add_prewarm_mesh(
            &mut cluster,
            &tree_pine_mesh,
            mats.foliage_shader_mat.clone().upcast(),
            true,
            row_center,
            &mut slot_idx,
        );

        // Vertex-colored trophy/activity geometry (shadow ON and OFF).
        let vcl_mat: Gd<Material> = mats.vertex_color_lit.clone().upcast();
        Self::add_prewarm_mesh(
            &mut cluster,
            &trophy_mesh,
            vcl_mat.clone(),
            true,
            row_center,
            &mut slot_idx,
        );
        Self::add_prewarm_mesh(
            &mut cluster,
            &trophy_mesh,
            vcl_mat,
            false,
            row_center,
            &mut slot_idx,
        );

        // Activity marker shader templates on both unit box and real trophy ArrayMesh (shadow OFF).
        for mat in activity_mats {
            Self::add_prewarm_mesh(
                &mut cluster,
                &box_unit_mesh,
                mat.clone(),
                false,
                row_center,
                &mut slot_idx,
            );
            Self::add_prewarm_mesh(
                &mut cluster,
                &trophy_mesh,
                mat.clone(),
                false,
                row_center,
                &mut slot_idx,
            );
        }

        // Stylized multi-material road vehicle shaders on unit box, single-mesh golf cart, and real built RoadVehicleKind mesh.
        for (_, mat, cast_shadow) in vehicle_prewarm {
            Self::add_prewarm_mesh(
                &mut cluster,
                &box_unit_mesh,
                mat.clone(),
                cast_shadow,
                row_center,
                &mut slot_idx,
            );
            Self::add_prewarm_mesh(
                &mut cluster,
                &golf_cart_mesh,
                mat.clone(),
                cast_shadow,
                row_center,
                &mut slot_idx,
            );
            Self::add_prewarm_mesh(
                &mut cluster,
                &road_vehicle_mesh,
                mat.clone(),
                cast_shadow,
                row_center,
                &mut slot_idx,
            );
        }

        // Stylized multi-material character shaders on unit box and real built PersonKind mesh.
        for (_, mat, cast_shadow) in person_prewarm {
            Self::add_prewarm_mesh(
                &mut cluster,
                &box_unit_mesh,
                mat.clone(),
                cast_shadow,
                row_center,
                &mut slot_idx,
            );
            Self::add_prewarm_mesh(
                &mut cluster,
                &person_mesh,
                mat.clone(),
                cast_shadow,
                row_center,
                &mut slot_idx,
            );
        }
        // Prewarm live GPU-skinned `Skeleton3D` + `Skin` shader specialization for all 4 person surfaces.
        let mut skinned_prewarm = spawn_skinned_person_node(
            &sample_skinned_person.mesh,
            &sample_skinned_person.skin,
            &sample_skinned_person.skeleton_spec,
        );
        skinned_prewarm.root.set_name("PrewarmSkinnedPerson");
        skinned_prewarm
            .mesh_instance
            .set_cast_shadows_setting(ShadowCastingSetting::ON);
        skinned_prewarm.root.set_position(Vector3::ZERO);
        cluster.add_child(&skinned_prewarm.root);

        // Stylized plush ferret fur, glossy eyes, moist nose/tongue, and detail shaders.
        for (_, mat, cast_shadow) in ferret_prewarm {
            Self::add_prewarm_mesh(
                &mut cluster,
                &box_unit_mesh,
                mat.clone(),
                cast_shadow,
                row_center,
                &mut slot_idx,
            );
        }

        // Native primitive water shader variants matching BoxMesh/CylinderMesh panels in landmarks.
        Self::add_prewarm_mesh(
            &mut cluster,
            &prim_box,
            mats.water_waterfall.clone().upcast(),
            false,
            row_center,
            &mut slot_idx,
        );
        Self::add_prewarm_mesh(
            &mut cluster,
            &prim_box,
            mats.water_pool.clone().upcast(),
            false,
            row_center,
            &mut slot_idx,
        );

        // Stylized Forward+ ability VFX spatial shaders (modes 0..=5 + luminous MultiMesh particle shader).
        for vmat in vfx_prewarm {
            Self::add_prewarm_mesh(
                &mut cluster,
                &box_unit_mesh,
                vmat,
                false,
                row_center,
                &mut slot_idx,
            );
        }
        Self::add_prewarm_multimesh(
            &mut cluster,
            &mesh_cache.particle_8x4,
            vfx_shaders.particle_glow.clone().upcast(),
            false,
            true,
            true,
            row_center,
            &mut slot_idx,
        );

        // MultiMesh specializations matching ferret particles, orchard apples, and rail sleepers.
        Self::add_prewarm_multimesh(
            &mut cluster,
            &mesh_cache.particle_8x4,
            mats.particle_unshaded.clone().upcast(),
            false,
            true,
            false,
            row_center,
            &mut slot_idx,
        );
        Self::add_prewarm_multimesh(
            &mut cluster,
            &mesh_cache.sphere_12x6,
            mats.apple_red.clone().upcast(),
            false,
            false,
            false,
            row_center,
            &mut slot_idx,
        );
        // Matches RailNetwork's MultiMeshInstance3D wooden sleepers (`rail_mesh.rs`).
        Self::add_prewarm_multimesh(
            &mut cluster,
            &mesh_cache.box_unit,
            mats.rail_tie.clone().upcast(),
            false,
            false,
            false,
            row_center,
            &mut slot_idx,
        );
        // Matches 3-ring camera-snapped GPU GrassField MultiMeshInstance3D (`grass_field.rs`).
        for gmat in grass_mats {
            Self::add_prewarm_multimesh(
                &mut cluster,
                grass_mesh,
                gmat.clone(),
                false,
                false,
                false,
                row_center,
                &mut slot_idx,
            );
        }

        // Warm clustered Forward+ OmniLight3D + ReflectionProbe specializations (mirrors add_interior_lighting).
        let warm = Color::from_rgb(1.0, 0.92, 0.78);
        let mut probe = ReflectionProbe::new_alloc();
        probe.set_size(Vector3::splat(
            PREWARM_PROBE_WORLD_SIZE_M / PREWARM_CLUSTER_SCALE,
        ));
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

        // Every canonical StandardMaterial3D in MaterialPalette on both tangentless ArrayMesh
        // (roads/rails/bridges/props) and tangent-carrying native primitive BoxMesh/CylinderMesh.
        for slot in 0..MaterialKey::COUNT {
            let Some(key) = MaterialKey::from_slot(slot) else {
                continue;
            };
            let cast_shadow = !matches!(
                key,
                MaterialKey::ParticleUnshaded
                    | MaterialKey::GlassCyan
                    | MaterialKey::GlassDome
                    | MaterialKey::FrostedGlass
                    | MaterialKey::SpaceGlass
                    | MaterialKey::SkyscraperGlass
                    | MaterialKey::HoardGlow
                    | MaterialKey::CrystalCyan
                    | MaterialKey::LampGlow
            );
            let mat: Gd<Material> = mats.material(key).clone().upcast();
            Self::add_prewarm_mesh(
                &mut cluster,
                &box_unit_mesh,
                mat.clone(),
                cast_shadow,
                row_center,
                &mut slot_idx,
            );
            Self::add_prewarm_mesh(
                &mut cluster,
                &prim_box,
                mat,
                cast_shadow,
                row_center,
                &mut slot_idx,
            );
        }

        // Story sticker and decal shaders (caller guards behind live RenderingDevice).
        match make_story_sticker_material(0, Color::WHITE) {
            Ok(mat) => Self::add_prewarm_mesh(
                &mut cluster,
                &box_unit_mesh,
                mat.upcast::<Material>(),
                false,
                row_center,
                &mut slot_idx,
            ),
            Err(err) => godot_warn!("Prewarm skipped story_sticker.gdshader: {err}"),
        }
        match make_story_decal_material([0.0, 0.0, 0.5, 0.25]) {
            Ok(mat) => Self::add_prewarm_mesh(
                &mut cluster,
                &box_unit_mesh,
                mat.upcast::<Material>(),
                false,
                row_center,
                &mut slot_idx,
            ),
            Err(err) => godot_warn!("Prewarm skipped story_decal.gdshader: {err}"),
        }

        parent.add_child(&cluster);
        cluster
    }

    fn position_prewarm_in_front_of_camera(node: &mut Gd<Node3D>, cam: &Gd<Camera3D>) {
        if !node.is_instance_valid()
            || !node.is_inside_tree()
            || !cam.is_instance_valid()
            || !cam.is_inside_tree()
        {
            return;
        }
        let tf = cam.get_global_transform();
        let fwd = -tf.basis.col_c();
        node.set_global_position(tf.origin + fwd * PREWARM_FORWARD_DIST_M);
    }

    fn step_shader_prewarm(st: &mut GameState, viewport_rid: Option<Rid>) {
        if let Some(node) = &mut st.prewarm_node {
            Self::position_prewarm_in_front_of_camera(node, &st.camera.camera);
        }
        st.prewarm_frames = st.prewarm_frames.saturating_add(1);
        if st.prewarm_frames < PREWARM_PROCESS_TICKS {
            return;
        }
        if let Some(mut node) = st.prewarm_node.take()
            && node.is_instance_valid()
        {
            node.queue_free();
        }
        st.prewarm_done = true;

        // Baseline compile counters AFTER prewarm so post-boot delta tracking measures 0 on steady state,
        // without enabling GPU render-time measurement during normal gameplay when F3 is Off.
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
        godot_print!(
            "Shader prewarm complete: ticks={} boot_compiles={}",
            st.prewarm_frames,
            boot_compiles
        );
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
    fn is_modal_open(st: &GameState) -> bool {
        st.hud.map_visible
            || st.activity_journal.is_visible()
            || st.wardrobe.is_visible()
            || st.controls_menu.is_visible()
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
        st.input.cancel_capture();
    }

    fn sync_mouse_capture(modal_open: bool) {
        Input::singleton().set_mouse_mode(if modal_open {
            MouseMode::VISIBLE
        } else {
            MouseMode::CAPTURED
        });
    }

    fn set_controls_menu_visible(st: &mut GameState, show: bool) {
        if show {
            Self::close_all_modals(st);
        } else {
            st.input.cancel_capture();
        }
        st.controls_menu.set_visible(show, &st.input);
        Self::sync_mouse_capture(show);
        st.hud.mark_dirty();
    }

    fn apply_journal_action(st: &mut GameState, action: JournalAction) {
        match action {
            JournalAction::Teleport(pos) => {
                st.activity_journal.set_visible(false);
                Self::sync_mouse_capture(false);
                Self::teleport_to_world_pos(st, Vector3::new(pos[0], pos[1], pos[2]), false);
            }
            JournalAction::Close => {
                st.activity_journal.set_visible(false);
                Self::sync_mouse_capture(false);
            }
        }
    }

    fn apply_controls_menu_action(st: &mut GameState, action: ControlsMenuAction) {
        match action {
            ControlsMenuAction::Close => {
                Self::set_controls_menu_visible(st, false);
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
                if let Err(err) = st.input.save_config() {
                    godot_error!("controls_config save failed: {err}");
                }
                st.controls_menu
                    .set_status_message("All controls reset to defaults • Saved!");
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
                st.ferret.refresh_gear_visuals();
                st.audio.play(SfxKind::ActivityChime, 0.08, -5.0);
                st.activities.on_gear_toggled();
                Self::process_activity_notifications(st);
                st.hud.mark_dirty();
            }
            WardrobeAction::UnequipAll => {
                st.ferret.gear.unequip_all();
                st.ferret.refresh_gear_visuals();
                st.audio.play(SfxKind::Dook, -0.15, -7.0);
                st.hud.mark_dirty();
            }
            WardrobeAction::Close => {
                st.wardrobe.set_visible(false, &st.ferret.gear, &st.input);
                Self::sync_mouse_capture(false);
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
            let cam_exclude_rid = st
                .ferret
                .mounted_vehicle_idx
                .and_then(|i| st.vehicles.mounted_vehicle_rid(i));
            st.camera
                .update_collision_ray(dt, fpos, host, cam_exclude_rid);
            timings.total_physics_ms = total_start.elapsed().as_secs_f32() * MS_PER_SEC_F32;
            st.last_timings = timings;
            return;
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
        RenderingServer::singleton().global_shader_parameter_set(
            &st.shader_globals.ferret_pos,
            &post_step_pos.to_variant(),
        );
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
                let veh_dt = if st.ferret.mounted_vehicle_idx.is_some() {
                    dt
                } else {
                    world_dt
                };
                st.vehicles.update(
                    veh_dt,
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
            st.ferret.set_mounted_vehicle(None);
            st.ferret.enter_ragdoll(Vector3::new(
                bail.launch_vel[0],
                bail.launch_vel[1],
                bail.launch_vel[2],
            ));
            st.prev_vehicle_pos = None;
            st.last_rider_vel = Vector3::ZERO;
            st.last_mounted_is_trick_ride = false;
            st.last_trick_in_air = false;
            st.last_trick_combo_count = 0;
            st.last_trick_hint = None;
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
                    st.vehicle_ram_cooldown_secs = VEHICLE_RAM_COOLDOWN_SECS;
                    for (lm_opt, is_chicken) in &n_hits {
                        let pts = if *is_chicken { 160 } else { 220 };
                        st.chaos.award_ragdoll("ROAD RAGE!", pts, *lm_opt);
                        st.audio.play(
                            if *is_chicken {
                                SfxKind::ChickenCluck
                            } else {
                                SfxKind::NpcYelp
                            },
                            0.08,
                            -4.0,
                        );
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
                    st.tackle_cooldown_secs = TACKLE_COOLDOWN_SECS;
                    let label = if is_ragdoll_bowl {
                        "FERRET BOWLING!"
                    } else {
                        "FERRET TACKLE!"
                    };
                    for (lm_opt, is_chicken) in &n_hits {
                        let pts = if *is_chicken { 150 } else { 210 };
                        st.chaos.award_ragdoll(label, pts, *lm_opt);
                        st.audio.play(
                            if *is_chicken {
                                SfxKind::ChickenCluck
                            } else {
                                SfxKind::NpcYelp
                            },
                            0.10,
                            -4.5,
                        );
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
            for ev in st.props.update(world_dt) {
                st.chaos.award_stunt(ev.stunt, ev.points, Some(ev.landmark));
                impact_count = impact_count.saturating_add(1);
                st.audio.play(
                    if ev.is_glass {
                        SfxKind::GlassShatter
                    } else {
                        SfxKind::WoodCrash
                    },
                    0.08,
                    -7.0,
                );
                st.camera.add_shake(0.18);
            }
            if impact_count > 0 {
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
        st.stray_dog.update(dt, dog_target);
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
        if let Some(nudge) = st.cleaning_bots.update(dt, fpos, st.ferret.live_velocity()) {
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

        // Build contextual [E] prompt into reused scratch buffer (dirty-checked in HudController).
        // Matches trigger_interact priority identically so prompt text always matches [E] action.
        st.prompt_buf.clear();
        if st.ferret.mounted_vehicle_idx.is_some() {
            if st.last_mounted_is_trick_ride {
                if let Some(hint) = st.last_trick_hint {
                    write_fmt(
                        &mut st.prompt_buf,
                        format_args!(
                            "{hint}  |  [Space] Hop  [F] Whip  [Shift] Bar  [C] Manual  [G] No-Hand  [E] Off"
                        ),
                    );
                } else {
                    st.prompt_buf.push_str(
                        "[Space] Hop  [F/RMB] Whip  [Shift] Barspin  [C] Manual/Style  [G] No-Hander  [E] Off",
                    );
                }
            } else {
                st.prompt_buf.push_str("[E] Hop Off Vehicle");
            }
            st.has_prompt = true;
        } else if st.ferret.grabbed_prop_idx.is_some() {
            st.prompt_buf
                .push_str("[E] Drop  |  [F] Yeet!  (Bring to Golden Hoard Den!)");
            st.has_prompt = true;
        } else if st.ferret.grabbed_npc_id.is_some() {
            let label = st.ferret.grabbed_npc_label.unwrap_or("Person");
            write_fmt(
                &mut st.prompt_buf,
                format_args!("[E] Drop {label}  |  [F] Yeet!"),
            );
            st.has_prompt = true;
        } else if let Some(near) = st
            .activities
            .nearest_interactable(fpos_arr, BEACON_INTERACT_RADIUS_M)
        {
            let kind_label = match near.kind {
                InteractableKind::Challenge(_) => "Trial",
                InteractableKind::Race(_) => "Race",
            };
            if near.best_medal.is_earned() {
                write_fmt(
                    &mut st.prompt_buf,
                    format_args!(
                        "[E] Replay {kind_label}: {} ({})",
                        near.title,
                        near.best_medal.short_label()
                    ),
                );
            } else {
                write_fmt(
                    &mut st.prompt_buf,
                    format_args!("[E] Start {kind_label}: {}", near.title),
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
            write_fmt(&mut st.prompt_buf, format_args!("[E] Trigger: {}", g.label));
            st.has_prompt = true;
        } else if let Some((_, vlabel, _)) = st.vehicles.find_nearest(fpos, 5.5) {
            write_fmt(&mut st.prompt_buf, format_args!("[E] Ride {vlabel}"));
            st.has_prompt = true;
        } else {
            let near_prop = st.props.find_nearest_prop(fpos, PROP_BITE_RADIUS_M);
            let near_npc = st.npcs.find_nearest_biteable_npc(fpos, NPC_BITE_RADIUS_M);
            match select_bite_target(near_prop.map(|p| p.2), near_npc.map(|n| n.dist_m)) {
                Some(BiteTargetChoice::Prop) => {
                    if let Some((_, plabel, _)) = near_prop {
                        write_fmt(&mut st.prompt_buf, format_args!("[E] Bite {plabel}"));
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
                        write_fmt(&mut st.prompt_buf, format_args!("[E] {verb} {}", n.label));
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
        let cam_exclude_rid = st
            .ferret
            .mounted_vehicle_idx
            .and_then(|i| st.vehicles.mounted_vehicle_rid(i));
        st.camera
            .update_collision_ray(dt, fpos, host, cam_exclude_rid);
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
        st.ferret.teleport(pos, ferret_yaw);
        st.prev_vehicle_pos = None;
        st.last_mounted_is_trick_ride = false;
        st.last_trick_in_air = false;
        st.last_trick_combo_count = 0;
        st.last_trick_hint = None;
        st.camera.override_pose = None;
        st.camera.yaw = cam_yaw;
        st.camera.smooth_target = pos + Vector3::new(0.0, 1.1, 0.0);

        let sev = st.streamer.update(pos, sync_all);
        Self::apply_stream_event(st, sev);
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
        let ground_y = st.map.height(pos[0], pos[2]);
        let y = if pos[1].is_finite() && pos[1] >= ground_y.max(TELEPORT_MIN_DRY_Y_M) {
            pos[1]
        } else {
            ground_y.max(TELEPORT_MIN_DRY_Y_M) + TELEPORT_GROUND_OFFSET_Y_M
        };
        let ferret_yaw = st.ferret.yaw;
        let cam_yaw = st.camera.yaw;
        Self::apply_world_teleport(
            st,
            Vector3::new(pos[0], y, pos[2]),
            ferret_yaw,
            cam_yaw,
            None,
            false,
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
            st.audio.play(
                if is_frozen {
                    SfxKind::TimeStopTick
                } else if *is_chicken {
                    SfxKind::ChickenCluck
                } else {
                    SfxKind::NpcYelp
                },
                if is_frozen { 0.34 } else { 0.08 },
                -4.0,
            );
        }
        if !n_hits.is_empty() {
            st.activities.on_ragdoll(n_hits.len() as u32);
        }
        if p_hits > 0 {
            st.activities.on_prop_impact(p_hits as u32);
        }
        if p_hits > 0 || !n_hits.is_empty() || has_ladle {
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
                Self::clear_grabs(st);
                st.ferret.enter_ragdoll(g.dir * g.power);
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
            st.ferret
                .enter_ragdoll(Vector3::new(imp[0], imp[1], imp[2]));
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
            st.ferret
                .enter_ragdoll(fwd * 6.0 + Vector3::new(0.0, 5.0, 0.0));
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
                    st.ferret.enter_ragdoll(Vector3::new(2.0, 5.5, 3.0));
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

        let mid = compute_screen_speed_lines(25.25, false, false);
        assert!(
            (mid - 0.5).abs() < 1e-3,
            "expected ~0.5 mid speed lines, got {mid}"
        );
        assert!((compute_screen_speed_lines(50.0, false, false) - 1.0).abs() < 1e-5);
        assert!(
            (compute_screen_speed_lines(8.0, true, false) - SPEED_LINES_BOOST_FLOOR).abs() < 1e-5
        );
    }
}
