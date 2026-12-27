//! Stylized vehicle geometry engine, multi-material converter, studio capture rig,
//! and canonical island vehicle runtime (hero vehicles, 12-vehicle showcase lot,
//! thematic parked road vehicles, and distance-streamed autonomous road traffic).

pub mod driving;
pub mod heavy_trucks;
pub mod leisure_utility;
pub mod materials;
pub mod primitives;
pub mod retro_cars;
pub mod service_fleet;
pub mod studio;
pub mod trick_rides;
pub mod tricks;

use crate::physics::godot_math::is_finite_vec3;
use crate::physics::tuning::{
    VEHICLE_BUMPER_MASK, VEHICLE_COLLISION_LAYER, VEHICLE_COLLISION_MASK, VEHICLE_SURFACE_MASK,
    wrap_angle_rad,
};
use crate::physics::vehicles::driving::{
    DriveStepPose, KAYAK_RIVER_CURRENT_MPS, LandDriveTuning, LandSurfaceSample,
    VehicleMotionState, WATER_BANK_ROLL_RAD, WATER_PLANING_PITCH_RAD, WaterDriveTuning,
    WaterSurfaceSample, resolve_wall_bounce, step_ghost_coast, step_land_drive, step_water_drive,
};
use crate::physics::vehicles::materials::VehicleMaterialSet;
use crate::physics::vehicles::primitives::VehicleMeshSet;
use crate::physics::vehicles::trick_rides::{
    BMX_COLLIDER_HALF_EXTENTS_M, BMX_CRANK_MESH_ROT_SIGN, BMX_CRANK_POS_M, BMX_FRONT_AXLE_Z_M,
    BMX_HEADTUBE_Z_M, BMX_REAR_AXLE_Z_M, BMX_RIDER_ORIGIN_M, BMX_WHEEL_RADIUS_M,
    SCOOTER_COLLIDER_HALF_EXTENTS_M, SCOOTER_FRONT_AXLE_Z_M, SCOOTER_HEADTUBE_Z_M,
    SCOOTER_REAR_AXLE_Z_M, SCOOTER_RIDER_ORIGIN_M, SCOOTER_WHEEL_RADIUS_M, build_bmx_bike_parts,
    build_trick_scooter_parts,
};
use crate::physics::vehicles::tricks::{
    BailEvent, StompedCombo, TrickInput, TrickRideKind, TrickRideState, step_trick_ride,
};
use crate::player::ferret::{FerretMountKind, FerretMountPoseInput};
use crate::world::landmarks::LandmarkId;
use crate::world::map::{IslandMap, RailLoopId, SEA_LEVEL, WaterBodyKind};
use crate::world::materials::MaterialPalette;
use crate::world::mesh_cache::MeshCache;
use crate::world::road_graph::{RoadTrafficSim, road_surface_y};
use godot::builtin::EulerOrder;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::{
    AnimatableBody3D, ArrayMesh, BoxShape3D, CollisionShape3D, MeshInstance3D, Node3D,
    PhysicsRayQueryParameters3D, StandardMaterial3D, StaticBody3D,
};
use godot::prelude::*;

const SMALL_VEHICLE_VIS_RANGE_M: f32 = 220.0;
const TRAIN_VIS_RANGE_M: f32 = 420.0;
const TRAIN_CAR_SPACING_M: f32 = 9.8;
const TRAIN_CAR_COUNT: usize = 2;
const TRAIN_LOOKAHEAD_M: f32 = 4.5;
const TRAIN_DECK_Y_OFFSET_M: f32 = 0.38;
const TRAIN_MIN_Y_ABOVE_SEA_M: f32 = 1.0;

const KAYAK_WATERLINE_OFFSET_M: f32 = 0.0;
const KAYAK_LAND_CLEARANCE_M: f32 = 0.12;
const SPEEDBOAT_WATERLINE_OFFSET_M: f32 = 0.05;
const SPEEDBOAT_LAND_CLEARANCE_M: f32 = 0.20;
const SPEEDBOAT_BAY_OPEN_MASK: f32 = -0.18;
const SPEEDBOAT_MIN_OFFSET_M: f32 = 28.0;
const SPEEDBOAT_MAX_OFFSET_M: f32 = 160.0;
const SPEEDBOAT_SEARCH_STEP_M: f32 = 4.0;
const UPPER_KAYAK_SEARCH_XZ: [f32; 2] = [-530.0, 95.0];

const MINE_CART_MIN_PROGRESS_M: f32 = -10.0;
const MINE_CART_MAX_PROGRESS_M: f32 = 28.0;
const RAM_MIN_SPEED_MPS: f32 = 5.0;
const MAX_TERRAIN_TILT_RAD: f32 = 0.26;
const MAX_STATIC_SURFACE_TILT_RAD: f32 = 0.85;
const BUMPER_RAY_HEIGHT_ROAD_M: f32 = 0.75;
const BUMPER_RAY_HEIGHT_SMALL_M: f32 = 0.42;
const WALL_VERTICAL_NORMAL_MAX_Y: f32 = 0.55;
const SURFACE_RAY_TOP_OFFSET_M: f32 = 1.35;
const SURFACE_RAY_BOTTOM_OFFSET_M: f32 = 0.50;
const SURFACE_MIN_NORMAL_Y: f32 = 0.45;
const SURFACE_STATIC_HEIGHT_EPS_M: f32 = 0.05;
const SURFACE_SLOPE_NORMAL_MAX_Y: f32 = 0.98;
const TRAIN_LOCO_HALF_EXTENTS_M: [f32; 3] = [1.40, 1.85, 4.65];
const TRAIN_CAR_HALF_EXTENTS_M: [f32; 3] = [1.38, 1.85, 4.70];
const RAIL_ON_TIME_SPEED_MPS: f32 = 22.0;
const RAIL_DERAILED_SPEED_AMPLITUDE_MPS: f32 = 6.5;
const RAIL_DERAILED_SPEED_FREQ_RAD: f32 = 1.15;
const RAIL_DERAILED_SPEED_MIN_MPS: f32 = 12.0;
const RAIL_DERAILED_SPEED_MAX_MPS: f32 = 30.0;
const RAIL_DERAILED_ROLL_SWAY_RAD: f32 = 0.085;
const RAIL_DERAILED_ROLL_FREQ_RAD: f32 = 3.4;
const RAIL_FESTIVE_ROOF_Y_M: f32 = 4.02;
const RAIL_FESTIVE_SIDE_Y_M: f32 = 2.95;
const RAIL_FESTIVE_SIDE_X_M: f32 = 1.46;
const MIN_DT_SECS: f32 = 0.0001;
const MAX_DT_SECS: f32 = 0.05;

/// Hysteresis radii, visibility range, and per-tick streaming budgets for autonomous road traffic
/// and canonical distance visibility / shadow culling across all island vehicles.
const TRAFFIC_STREAM_IN_M: f32 = 240.0;
const TRAFFIC_STREAM_OUT_M: f32 = 280.0;
const TRAFFIC_VIS_RANGE_END_M: f32 = 250.0;
const VEHICLE_SHADOW_ENABLE_DIST_M: f32 = 44.0;
const VEHICLE_SHADOW_DISABLE_DIST_M: f32 = 50.0;
const VEHICLE_VIS_SHOW_DIST_M: f32 = 225.0;
const VEHICLE_VIS_HIDE_DIST_M: f32 = 235.0;
const TRAIN_VIS_SHOW_DIST_M: f32 = 425.0;
const TRAIN_VIS_HIDE_DIST_M: f32 = 445.0;
const TRAFFIC_HAZARD_MIN_SPEED_MPS: f32 = 0.5;
const MAX_TRAFFIC_NEW_SPAWNS_PER_TICK: usize = 3;
const MAX_TRAFFIC_DESPAWNS_PER_TICK: usize = 3;
const MAX_TRAFFIC_POOL_PER_KIND: usize = 6;
const RAIL_LUT_SAMPLES: usize = 256;
const CAVE_UNDERPASS_FLOOR_MARGIN_M: f32 = 0.50;
const CAVE_UNDERPASS_STEP_UP_M: f32 = 1.50;

/// Canonical pure-Rust hysteresis shadow-casting rule for all Showcase, landmark, hero, and
/// autonomous road traffic vehicles: crisp shadows within `44 m` or while mounted, culled past `50 m`.
fn compute_vehicle_shadow_enabled(currently_enabled: bool, is_mounted: bool, dist_sq: f32) -> bool {
    if is_mounted {
        return true;
    }
    if !dist_sq.is_finite() {
        return false;
    }
    if dist_sq <= VEHICLE_SHADOW_ENABLE_DIST_M * VEHICLE_SHADOW_ENABLE_DIST_M {
        true
    } else if dist_sq >= VEHICLE_SHADOW_DISABLE_DIST_M * VEHICLE_SHADOW_DISABLE_DIST_M {
        false
    } else {
        currently_enabled
    }
}

/// Canonical pure-Rust hysteresis visibility culling outside vehicle `visibility_range_end`
/// (`225/235 m` for road/showcase/specialty vehicles; `425/445 m` for express rail trains) so
/// parked/far vehicles incur zero RenderingServer traversal across distant biomes with zero pop-in.
fn compute_vehicle_visible(
    currently_visible: bool,
    is_mounted: bool,
    is_train: bool,
    dist_sq: f32,
) -> bool {
    if is_mounted || !dist_sq.is_finite() {
        return true;
    }
    let (show_r, hide_r) = if is_train {
        (TRAIN_VIS_SHOW_DIST_M, TRAIN_VIS_HIDE_DIST_M)
    } else {
        (VEHICLE_VIS_SHOW_DIST_M, VEHICLE_VIS_HIDE_DIST_M)
    };
    if dist_sq <= show_r * show_r {
        true
    } else if dist_sq >= hide_r * hide_r {
        false
    } else {
        currently_visible
    }
}

/// Pure-Rust resolution of downward surface ray hit height vs terrain `base_y_m`, preserving
/// cave/underpass floors when the vehicle is already below exterior terrain height.
fn resolve_land_surface_hit_y(prev_y: f32, hit_y: f32, base_y_m: f32) -> (f32, bool) {
    if prev_y < base_y_m - CAVE_UNDERPASS_FLOOR_MARGIN_M && hit_y <= prev_y + CAVE_UNDERPASS_STEP_UP_M
    {
        (hit_y, true)
    } else {
        let resolved = hit_y.max(base_y_m);
        (resolved, hit_y > base_y_m + SURFACE_STATIC_HEIGHT_EPS_M)
    }
}

/// Sanitize fixed-step `dt` so `NaN` or `±Inf` never poisons `elapsed_secs` or vehicle kinematics.
fn sanitize_vehicle_dt(dt: f32) -> f32 {
    if dt.is_finite() {
        dt.clamp(MIN_DT_SECS, MAX_DT_SECS)
    } else {
        MIN_DT_SECS
    }
}

// Verified 12-Vehicle Island Auto Showcase Lot near AppleOrchardMarket spawn (flat 0.40 deg meadow).
pub const SHOWCASE_ANCHOR_XZ: [f32; 2] = [-400.0, -104.0];
pub const SHOWCASE_LOT_YAW_RAD: f32 = 1.30;
pub const SHOWCASE_VEHICLE_YAW_RAD: f32 = 1.65;
const SHOWCASE_COL_STEP_M: f32 = 6.5;
const SHOWCASE_ROW_STEP_M: f32 = 10.0;

// Clear flat meadow apron placements for the Orchard trick rides (~8–10 m from player spawn, south of FenceSouth).
const ORCHARD_SCOOTER_LOCAL_XZ_DYAW: (f32, f32, f32) = (-19.0, 28.0, -2.2);
const ORCHARD_BMX_LOCAL_XZ_DYAW: (f32, f32, f32) = (-12.5, 29.0, -2.2);
// Clear flat SkateDeck apron placements at Suburban Skate Park facing the funbox & halfpipe.
const SKATE_PARK_DECK_Y_M: f32 = 0.24;
const SKATE_PARK_SCOOTER_LOCAL_XZ_DYAW: (f32, f32, f32) = (-4.5, 10.5, std::f32::consts::PI);
const SKATE_PARK_BMX_LOCAL_XZ_DYAW: (f32, f32, f32) = (4.5, 10.5, std::f32::consts::PI);

/// Canonical catalog of all 12 stylized multi-material road vehicles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum RoadVehicleKind {
    GarbageTruck = 0,
    IceCreamTruck = 1,
    DumpTruck = 2,
    FireTruck = 3,
    PoliceSuv = 4,
    YellowDeliveryVan = 5,
    CompactBlueSedan = 6,
    MintConvertible = 7,
    RedVintagePickup = 8,
    YellowRetroTaxi = 9,
    CamperVan = 10,
    GolfCart = 11,
}

impl RoadVehicleKind {
    /// Total count of stylized road vehicles.
    pub const COUNT: usize = 12;

    /// Ordered list of all 12 stylized road vehicles matching the two reference sheets.
    pub const ALL: [RoadVehicleKind; 12] = [
        RoadVehicleKind::GarbageTruck,
        RoadVehicleKind::IceCreamTruck,
        RoadVehicleKind::DumpTruck,
        RoadVehicleKind::FireTruck,
        RoadVehicleKind::PoliceSuv,
        RoadVehicleKind::YellowDeliveryVan,
        RoadVehicleKind::CompactBlueSedan,
        RoadVehicleKind::MintConvertible,
        RoadVehicleKind::RedVintagePickup,
        RoadVehicleKind::YellowRetroTaxi,
        RoadVehicleKind::CamperVan,
        RoadVehicleKind::GolfCart,
    ];

    /// First 6 utility/service vehicles (Reference Image 1 order).
    pub const UTILITY_SIX: [RoadVehicleKind; 6] = [
        RoadVehicleKind::GarbageTruck,
        RoadVehicleKind::IceCreamTruck,
        RoadVehicleKind::DumpTruck,
        RoadVehicleKind::FireTruck,
        RoadVehicleKind::PoliceSuv,
        RoadVehicleKind::YellowDeliveryVan,
    ];

    /// Second 6 retro/leisure vehicles (Reference Image 2 order).
    pub const RETRO_SIX: [RoadVehicleKind; 6] = [
        RoadVehicleKind::CompactBlueSedan,
        RoadVehicleKind::MintConvertible,
        RoadVehicleKind::RedVintagePickup,
        RoadVehicleKind::YellowRetroTaxi,
        RoadVehicleKind::CamperVan,
        RoadVehicleKind::GolfCart,
    ];

    /// Dense array index `0..12` matching [`Self::ALL`].
    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Stable `snake_case` identifier for filenames, node names, and screenshot captures.
    pub const fn slug(self) -> &'static str {
        match self {
            Self::GarbageTruck => "garbage_truck",
            Self::IceCreamTruck => "ice_cream_truck",
            Self::DumpTruck => "dump_truck",
            Self::FireTruck => "fire_truck",
            Self::PoliceSuv => "police_suv",
            Self::YellowDeliveryVan => "yellow_delivery_van",
            Self::CompactBlueSedan => "compact_blue_sedan",
            Self::MintConvertible => "mint_convertible",
            Self::RedVintagePickup => "red_vintage_pickup",
            Self::YellowRetroTaxi => "yellow_retro_taxi",
            Self::CamperVan => "camper_van",
            Self::GolfCart => "golf_cart",
        }
    }

    /// Human-readable UI label for prompts and HUD display.
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::GarbageTruck => "Garbage Truck",
            Self::IceCreamTruck => "Ice Cream Truck",
            Self::DumpTruck => "Dump Truck",
            Self::FireTruck => "Fire Truck",
            Self::PoliceSuv => "Police SUV",
            Self::YellowDeliveryVan => "Delivery Van",
            Self::CompactBlueSedan => "Compact Sedan",
            Self::MintConvertible => "Mint Convertible",
            Self::RedVintagePickup => "Vintage Pickup",
            Self::YellowRetroTaxi => "Retro Taxi",
            Self::CamperVan => "Camper Van",
            Self::GolfCart => "Golf Cart",
        }
    }

    /// Target stylized outer dimensions `[width_m, height_m, length_m]` for builders and placement.
    pub const fn target_dimensions_m(self) -> [f32; 3] {
        match self {
            Self::GarbageTruck => [2.35, 2.85, 5.55],
            Self::IceCreamTruck => [2.10, 3.45, 4.65],
            Self::DumpTruck => [2.35, 2.75, 5.20],
            Self::FireTruck => [2.35, 3.10, 5.60],
            Self::PoliceSuv => [2.02, 2.18, 4.35],
            Self::YellowDeliveryVan => [2.00, 2.25, 4.30],
            Self::CompactBlueSedan => [1.75, 1.88, 3.45],
            Self::MintConvertible => [1.78, 1.38, 3.60],
            Self::RedVintagePickup => [1.95, 2.00, 4.30],
            Self::YellowRetroTaxi => [1.75, 1.82, 3.45],
            Self::CamperVan => [1.90, 2.55, 4.15],
            Self::GolfCart => [1.45, 1.95, 2.55],
        }
    }

    /// Approximate collider half-extents `[hx_m, hy_m, hz_m]` for physics and parking clearance.
    pub const fn collider_half_extents_m(self) -> [f32; 3] {
        let [w, h, l] = self.target_dimensions_m();
        [w * 0.5, h * 0.5, l * 0.5]
    }
}

/// Build the canonical pure-Rust 5-channel sculpted mesh set for any [`RoadVehicleKind`].
pub fn build_road_vehicle_mesh_set(kind: RoadVehicleKind) -> VehicleMeshSet {
    match kind {
        RoadVehicleKind::GarbageTruck => heavy_trucks::build_garbage_truck(),
        RoadVehicleKind::IceCreamTruck => heavy_trucks::build_ice_cream_truck(),
        RoadVehicleKind::DumpTruck => heavy_trucks::build_dump_truck(),
        RoadVehicleKind::FireTruck => service_fleet::build_fire_truck(),
        RoadVehicleKind::PoliceSuv => service_fleet::build_police_suv(),
        RoadVehicleKind::YellowDeliveryVan => service_fleet::build_yellow_delivery_van(),
        RoadVehicleKind::CompactBlueSedan => retro_cars::build_compact_blue_sedan(),
        RoadVehicleKind::MintConvertible => retro_cars::build_mint_convertible(),
        RoadVehicleKind::RedVintagePickup => leisure_utility::build_red_vintage_pickup(),
        RoadVehicleKind::YellowRetroTaxi => retro_cars::build_yellow_retro_taxi(),
        RoadVehicleKind::CamperVan => leisure_utility::build_camper_van(),
        RoadVehicleKind::GolfCart => leisure_utility::build_golf_cart(),
    }
}

/// Canonical timetable / mood state for an island rail loop train.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum RailScheduleState {
    #[default]
    OnTime,
    DerailedFestive,
}

impl RailScheduleState {
    /// Stable `snake_case` identifier for telemetry, saves, and scripts.
    pub const fn id(self) -> &'static str {
        match self {
            Self::OnTime => "on_time",
            Self::DerailedFestive => "derailed_festive",
        }
    }
}

#[inline]
const fn rail_loop_index(loop_id: RailLoopId) -> usize {
    match loop_id {
        RailLoopId::MainLoop => 0,
        RailLoopId::MegalopolisLoop => 1,
    }
}

/// Compute `(speed_mps, roll_sway_rad)` for a rail loop train at `elapsed_secs`.
///
/// Non-finite `elapsed_secs` values (`NaN`, `±Inf`) are treated safely as `0.0`.
pub fn compute_rail_train_motion(state: RailScheduleState, elapsed_secs: f32) -> (f32, f32) {
    let t = if elapsed_secs.is_finite() {
        elapsed_secs
    } else {
        0.0
    };
    match state {
        RailScheduleState::OnTime => (RAIL_ON_TIME_SPEED_MPS, 0.0),
        RailScheduleState::DerailedFestive => {
            let speed_mps = (RAIL_ON_TIME_SPEED_MPS
                + RAIL_DERAILED_SPEED_AMPLITUDE_MPS * (t * RAIL_DERAILED_SPEED_FREQ_RAD).sin())
            .clamp(RAIL_DERAILED_SPEED_MIN_MPS, RAIL_DERAILED_SPEED_MAX_MPS);
            let roll_sway_rad =
                RAIL_DERAILED_ROLL_SWAY_RAD * (t * RAIL_DERAILED_ROLL_FREQ_RAD).sin();
            (speed_mps, roll_sway_rad)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VehicleKind {
    RailTrain(RailLoopId),
    MineCart,
    GolfCart,
    RiverKayak,
    Tractor,
    Speedboat,
    Scooter,
    TrickScooter,
    BmxBike,
    RoadVehicle(RoadVehicleKind),
}

/// Full 3D rider mount target passed directly to `FerretAgent::apply_mounted_frame`.
#[derive(Debug, Clone, Copy)]
pub struct RiderMountPose {
    pub world_pos: Vector3,
    pub euler_yxz: Vector3,
    pub mount_input: FerretMountPoseInput,
}

/// Diagnostic snapshot of a vehicle's live Godot collider node for automated tests.
#[derive(Debug, Clone)]
pub struct VehicleDebugInfo {
    pub node_class: String,
    pub collision_layer: u32,
    pub pos: Vector3,
    pub rot: Vector3,
    pub speed: f32,
    pub label: &'static str,
}

/// Outcome of a single fixed-tick [`VehicleWorld::update`] call.
#[derive(Debug, Clone, Default)]
pub struct VehicleStepResult {
    pub rider_pose: Option<RiderMountPose>,
    pub rider_vel: Vector3,
    pub ram_hit: Option<(Vector3, f32)>,
    pub wall_crash: Option<(Vector3, f32)>,
    pub trick_jumped: bool,
    pub trick_triggered: Option<&'static str>,
    pub stomped_combo: Option<StompedCombo>,
    pub trick_bail: Option<BailEvent>,
    pub live_trick_hint: Option<&'static str>,
    pub mounted_is_trick_ride: bool,
    pub trick_in_air: bool,
    pub trick_combo_count: u32,
}

struct TrickRigNodes {
    bars_fork: Gd<MeshInstance3D>,
    frame_deck: Gd<MeshInstance3D>,
    front_wheel: Gd<MeshInstance3D>,
    rear_wheel: Gd<MeshInstance3D>,
    crank_pedals: Option<Gd<MeshInstance3D>>,
}

struct TrickScooterMeshes {
    frame_deck: Gd<ArrayMesh>,
    bars_fork: Gd<ArrayMesh>,
    front_wheel: Gd<ArrayMesh>,
    rear_wheel: Gd<ArrayMesh>,
}

struct BmxBikeMeshes {
    frame: Gd<ArrayMesh>,
    bars_fork: Gd<ArrayMesh>,
    crank_pedals: Gd<ArrayMesh>,
    front_wheel: Gd<ArrayMesh>,
    rear_wheel: Gd<ArrayMesh>,
}

struct TrainCar {
    body: Gd<AnimatableBody3D>,
    rid: Rid,
}

pub struct Vehicle {
    pub kind: VehicleKind,
    pub node: Gd<Node3D>,
    pub collider_rid: Rid,
    pub pos: Vector3,
    pub yaw: f32,
    pub speed: f32,
    pub rail_t: f32,
    pub label: &'static str,
    pub mine_origin: Vector3,
    pub mine_yaw: f32,
    pub mine_progress: f32,
    pub motion: VehicleMotionState,
    train_cars: Vec<TrainCar>,
    trick_state: Option<TrickRideState>,
    trick_rig: Option<TrickRigNodes>,
    shadow_meshes: Vec<Gd<MeshInstance3D>>,
    shadow_enabled: bool,
    vis_culled: bool,
}

impl Vehicle {
    /// Apply canonical distance visibility culling and hysteresis shadow culling with zero
    /// per-frame Godot FFI writes when steady.
    #[inline]
    fn update_visibility_and_shadow_lod(&mut self, focus_pos: Vector3, is_mounted: bool) {
        if !is_finite_vec3(focus_pos) || !is_finite_vec3(self.pos) {
            return;
        }
        let dx = self.pos.x - focus_pos.x;
        let dz = self.pos.z - focus_pos.z;
        let dist_sq = dx * dx + dz * dz;
        let is_train = matches!(self.kind, VehicleKind::RailTrain(_));
        let want_visible =
            compute_vehicle_visible(!self.vis_culled, is_mounted, is_train, dist_sq);
        if want_visible == self.vis_culled && self.node.is_instance_valid() {
            self.node.set_visible(want_visible);
            if want_visible {
                self.node.reset_physics_interpolation();
            }
            self.vis_culled = !want_visible;
        }
        if self.shadow_meshes.is_empty() {
            return;
        }
        let want_shadow =
            want_visible && compute_vehicle_shadow_enabled(self.shadow_enabled, is_mounted, dist_sq);
        if want_shadow == self.shadow_enabled {
            return;
        }
        let setting = if want_shadow {
            ShadowCastingSetting::ON
        } else {
            ShadowCastingSetting::OFF
        };
        for mi in &mut self.shadow_meshes {
            if mi.is_instance_valid() {
                mi.set_cast_shadows_setting(setting);
            }
        }
        self.shadow_enabled = want_shadow;
    }
}

struct TrafficVisualSlot {
    body: Gd<AnimatableBody3D>,
    mesh_instance: Gd<MeshInstance3D>,
    shadow_enabled: bool,
    collider_rid: Rid,
    active_name: StringName,
    parked_name: StringName,
}

#[derive(Clone, Copy)]
struct RailPoseSample {
    pos: Vector3,
    yaw: f32,
    pitch: f32,
}

struct RailLoopLut {
    length_m: f32,
    samples: Vec<RailPoseSample>,
}

impl RailLoopLut {
    fn build(map: &IslandMap, loop_id: RailLoopId) -> Self {
        let length_m = map.rail_loop_length(loop_id).max(100.0);
        let mut samples = Vec::with_capacity(RAIL_LUT_SAMPLES);
        for i in 0..RAIL_LUT_SAMPLES {
            let t = i as f32 / RAIL_LUT_SAMPLES as f32;
            let (pos, yaw, pitch) = sample_train_pose(map, loop_id, t);
            samples.push(RailPoseSample { pos, yaw, pitch });
        }
        Self { length_m, samples }
    }

    fn sample(&self, rail_t: f32) -> (Vector3, f32, f32) {
        let count = self.samples.len();
        if count == 0 {
            return (Vector3::ZERO, 0.0, 0.0);
        }
        let t = if rail_t.is_finite() {
            rail_t.rem_euclid(1.0)
        } else {
            0.0
        };
        let f = t * count as f32;
        let idx0 = (f.floor() as usize) % count;
        let idx1 = (idx0 + 1) % count;
        let alpha = (f - f.floor()).clamp(0.0, 1.0);
        let a = self.samples[idx0];
        let b = self.samples[idx1];
        let pos = a.pos.lerp(b.pos, alpha);
        let dyaw = wrap_angle_rad(b.yaw - a.yaw);
        let yaw = wrap_angle_rad(a.yaw + dyaw * alpha);
        let pitch = a.pitch + (b.pitch - a.pitch) * alpha;
        (pos, yaw, pitch)
    }
}

/// Canonical island vehicle world hosting hero/showcase/landmark vehicles (`0..vehicles.len()`)
/// and distance-streamed autonomous road traffic (`vehicles.len()..`).
pub struct VehicleWorld {
    pub root: Gd<Node3D>,
    pub vehicles: Vec<Vehicle>,
    material_set: VehicleMaterialSet,
    road_meshes: [Gd<ArrayMesh>; RoadVehicleKind::COUNT],
    road_collider_shapes: [Gd<BoxShape3D>; RoadVehicleKind::COUNT],
    traffic_sim: RoadTrafficSim,
    traffic_nodes: Vec<Option<TrafficVisualSlot>>,
    traffic_pool: [Vec<TrafficVisualSlot>; RoadVehicleKind::COUNT],
    next_traffic_pool_seq: u32,
    active_traffic_visuals: usize,
    active_mounted_traffic: Option<usize>,
    prev_mounted_idx: Option<usize>,
    hijacked_motion: VehicleMotionState,
    hijacked_visual_pose: Option<DriveStepPose>,
    coasting_traffic: Option<(usize, VehicleMotionState, DriveStepPose)>,
    elapsed_secs: f32,
    rider_elapsed_secs: f32,
    rail_luts: [RailLoopLut; 2],
    rail_schedule_states: [RailScheduleState; 2],
    rail_festive_banners: [Vec<Gd<Node3D>>; 2],
    wall_ray_query: Gd<PhysicsRayQueryParameters3D>,
    wall_exclude_arr: Array<Rid>,
    wall_last_excluded_rid: Option<Rid>,
    surface_ray_query: Gd<PhysicsRayQueryParameters3D>,
    surface_exclude_arr: Array<Rid>,
    surface_last_excluded_rid: Option<Rid>,
    obstacle_scratch: Vec<[f32; 3]>,
    hazard_positions: Vec<[f32; 3]>,
}

fn road_drive_tuning(kind: RoadVehicleKind) -> LandDriveTuning {
    let [w, _h, l] = kind.target_dimensions_m();
    let half_len_m = l * 0.35;
    let half_wid_m = w * 0.42;
    match kind {
        RoadVehicleKind::GarbageTruck | RoadVehicleKind::DumpTruck | RoadVehicleKind::FireTruck => {
            LandDriveTuning {
                accel_mps2: 22.0,
                min_speed_mps: -9.0,
                max_speed_mps: 24.0,
                coast_drag_rate_hz: 3.1,
                steer_rate_rad: 1.75,
                rider_height_m: 2.55,
                half_len_m,
                half_wid_m,
                ground_offset_m: 0.0,
                stunt_hop_mps: 0.0,
                spring_stiffness: 75.0,
                spring_damping: 10.0,
                squat_gain: 0.0036,
                roll_gain: 0.052,
            }
        }
        RoadVehicleKind::IceCreamTruck
        | RoadVehicleKind::YellowDeliveryVan
        | RoadVehicleKind::CamperVan => LandDriveTuning {
            accel_mps2: 25.0,
            min_speed_mps: -10.0,
            max_speed_mps: 27.0,
            coast_drag_rate_hz: 2.7,
            steer_rate_rad: 1.95,
            rider_height_m: 2.25,
            half_len_m,
            half_wid_m,
            ground_offset_m: 0.0,
            stunt_hop_mps: 0.0,
            spring_stiffness: 88.0,
            spring_damping: 10.8,
            squat_gain: 0.0040,
            roll_gain: 0.058,
        },
        RoadVehicleKind::PoliceSuv | RoadVehicleKind::RedVintagePickup => LandDriveTuning {
            accel_mps2: 32.0,
            min_speed_mps: -12.0,
            max_speed_mps: 34.0,
            coast_drag_rate_hz: 2.2,
            steer_rate_rad: 2.15,
            rider_height_m: 1.95,
            half_len_m,
            half_wid_m,
            ground_offset_m: 0.0,
            stunt_hop_mps: 0.0,
            spring_stiffness: 102.0,
            spring_damping: 12.0,
            squat_gain: 0.0042,
            roll_gain: 0.055,
        },
        RoadVehicleKind::CompactBlueSedan
        | RoadVehicleKind::MintConvertible
        | RoadVehicleKind::YellowRetroTaxi => LandDriveTuning {
            accel_mps2: 30.0,
            min_speed_mps: -11.0,
            max_speed_mps: 32.0,
            coast_drag_rate_hz: 2.1,
            steer_rate_rad: 2.35,
            rider_height_m: if kind == RoadVehicleKind::MintConvertible {
                1.18
            } else {
                1.78
            },
            half_len_m,
            half_wid_m,
            ground_offset_m: 0.0,
            stunt_hop_mps: 0.0,
            spring_stiffness: 108.0,
            spring_damping: 12.6,
            squat_gain: 0.0040,
            roll_gain: 0.050,
        },
        RoadVehicleKind::GolfCart => golf_cart_tuning(half_len_m, half_wid_m),
    }
}

fn golf_cart_tuning(half_len_m: f32, half_wid_m: f32) -> LandDriveTuning {
    LandDriveTuning {
        accel_mps2: 24.0,
        min_speed_mps: -10.0,
        max_speed_mps: 26.0,
        coast_drag_rate_hz: 2.6,
        steer_rate_rad: 2.25,
        rider_height_m: 1.32,
        half_len_m,
        half_wid_m,
        ground_offset_m: 0.0,
        stunt_hop_mps: 4.8,
        spring_stiffness: 112.0,
        spring_damping: 11.2,
        squat_gain: 0.0048,
        roll_gain: 0.068,
    }
}

fn land_tuning_for_vehicle(kind: VehicleKind) -> Option<LandDriveTuning> {
    match kind {
        VehicleKind::RoadVehicle(road_kind) => Some(road_drive_tuning(road_kind)),
        VehicleKind::GolfCart => Some(golf_cart_tuning(1.05, 0.65)),
        VehicleKind::Tractor => Some(LandDriveTuning {
            accel_mps2: 30.0,
            min_speed_mps: -10.0,
            max_speed_mps: 24.0,
            coast_drag_rate_hz: 3.8,
            steer_rate_rad: 1.85,
            rider_height_m: 2.15,
            half_len_m: 1.35,
            half_wid_m: 0.85,
            ground_offset_m: 0.20,
            stunt_hop_mps: 0.0,
            spring_stiffness: 82.0,
            spring_damping: 10.2,
            squat_gain: 0.0046,
            roll_gain: 0.060,
        }),
        VehicleKind::Scooter => Some(LandDriveTuning {
            accel_mps2: 32.0,
            min_speed_mps: -9.0,
            max_speed_mps: 28.0,
            coast_drag_rate_hz: 2.4,
            steer_rate_rad: 2.7,
            rider_height_m: 1.25,
            half_len_m: 0.72,
            half_wid_m: 0.34,
            ground_offset_m: 0.15,
            stunt_hop_mps: 5.2,
            spring_stiffness: 118.0,
            spring_damping: 11.8,
            squat_gain: 0.0052,
            roll_gain: 0.075,
        }),
        VehicleKind::TrickScooter
        | VehicleKind::BmxBike
        | VehicleKind::RailTrain(_)
        | VehicleKind::MineCart
        | VehicleKind::RiverKayak
        | VehicleKind::Speedboat => None,
    }
}

fn water_tuning_for_vehicle(kind: VehicleKind) -> Option<WaterDriveTuning> {
    match kind {
        VehicleKind::RiverKayak => Some(WaterDriveTuning {
            accel_mps2: 18.0,
            min_speed_mps: -6.0,
            max_speed_mps: 18.0,
            coast_drag_rate_hz: 1.85,
            steer_rate_rad: 2.2,
            rider_height_m: 0.95,
            waterline_offset_m: KAYAK_WATERLINE_OFFSET_M,
            land_clearance_m: KAYAK_LAND_CLEARANCE_M,
            river_current_mps: KAYAK_RIVER_CURRENT_MPS,
            planing_pitch_rad: WATER_PLANING_PITCH_RAD * 0.75,
            bank_roll_rad: WATER_BANK_ROLL_RAD * 0.85,
            idle_turn_frac: 0.45,
        }),
        VehicleKind::Speedboat => Some(WaterDriveTuning {
            accel_mps2: 30.0,
            min_speed_mps: -10.0,
            max_speed_mps: 26.0,
            coast_drag_rate_hz: 1.5,
            steer_rate_rad: 2.0,
            rider_height_m: 1.35,
            waterline_offset_m: SPEEDBOAT_WATERLINE_OFFSET_M,
            land_clearance_m: SPEEDBOAT_LAND_CLEARANCE_M,
            river_current_mps: 0.0,
            planing_pitch_rad: WATER_PLANING_PITCH_RAD,
            bank_roll_rad: WATER_BANK_ROLL_RAD,
            idle_turn_frac: 0.25,
        }),
        _ => None,
    }
}

fn single_mesh_half_extents_m(kind: VehicleKind) -> [f32; 3] {
    match kind {
        VehicleKind::MineCart => [0.80, 0.68, 1.20],
        VehicleKind::RiverKayak => [0.46, 0.30, 1.85],
        VehicleKind::Tractor => [1.12, 1.32, 1.60],
        VehicleKind::Speedboat => [1.10, 0.65, 2.60],
        VehicleKind::Scooter => [0.38, 0.58, 0.94],
        VehicleKind::TrickScooter => SCOOTER_COLLIDER_HALF_EXTENTS_M,
        VehicleKind::BmxBike => BMX_COLLIDER_HALF_EXTENTS_M,
        VehicleKind::GolfCart => RoadVehicleKind::GolfCart.collider_half_extents_m(),
        VehicleKind::RoadVehicle(rk) => rk.collider_half_extents_m(),
        VehicleKind::RailTrain(_) => TRAIN_LOCO_HALF_EXTENTS_M,
    }
}

fn bumper_ray_height_m(kind: VehicleKind) -> f32 {
    match kind {
        VehicleKind::Scooter | VehicleKind::TrickScooter | VehicleKind::BmxBike => {
            BUMPER_RAY_HEIGHT_SMALL_M
        }
        _ => BUMPER_RAY_HEIGHT_ROAD_M,
    }
}

fn make_multi_surface_mesh(name: &str, mesh: &Gd<ArrayMesh>, vis_range_end_m: f32) -> Gd<MeshInstance3D> {
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name(name);
    mi.set_mesh(mesh);
    mi.set_cast_shadows_setting(ShadowCastingSetting::ON);
    mi.set_visibility_range_end(vis_range_end_m);
    mi
}

#[allow(clippy::too_many_arguments)]
fn spawn_trick_ride(
    root: &mut Gd<Node3D>,
    name: &str,
    kind: VehicleKind,
    label: &'static str,
    collider_shape: &Gd<BoxShape3D>,
    half_extents: [f32; 3],
    headtube_z_m: f32,
    wheel_radius_m: f32,
    front_axle_z_m: f32,
    rear_axle_z_m: f32,
    bars_fork_mesh: &Gd<ArrayMesh>,
    frame_deck_mesh: &Gd<ArrayMesh>,
    front_wheel_mesh: &Gd<ArrayMesh>,
    rear_wheel_mesh: &Gd<ArrayMesh>,
    crank_pedals_mesh: Option<&Gd<ArrayMesh>>,
    map: &IslandMap,
    x: f32,
    z: f32,
    yaw: f32,
    y_extra_m: f32,
) -> Vehicle {
    let pos = Vector3::new(x, map.height(x, z) + y_extra_m, z);
    let (pitch, roll) = sample_terrain_pitch_roll(map, x, z, yaw, half_extents[2], half_extents[0]);
    let (mut body, collider_rid) = make_vehicle_body(name, half_extents, Some(collider_shape));

    let mut headtube_pivot = Node3D::new_alloc();
    headtube_pivot.set_name("HeadtubePivot");
    headtube_pivot.set_position(Vector3::new(0.0, 0.0, headtube_z_m));

    let mut bars_fork =
        make_multi_surface_mesh("BarsForkMesh", bars_fork_mesh, SMALL_VEHICLE_VIS_RANGE_M);
    let mut front_wheel =
        make_multi_surface_mesh("FrontWheelMesh", front_wheel_mesh, SMALL_VEHICLE_VIS_RANGE_M);
    front_wheel.set_position(Vector3::new(
        0.0,
        wheel_radius_m,
        front_axle_z_m - headtube_z_m,
    ));
    bars_fork.add_child(&front_wheel);
    headtube_pivot.add_child(&bars_fork);
    body.add_child(&headtube_pivot);

    let mut whip_pivot = Node3D::new_alloc();
    whip_pivot.set_name("WhipPivot");
    whip_pivot.set_position(Vector3::new(0.0, 0.0, headtube_z_m));

    let mut frame_deck =
        make_multi_surface_mesh("FrameDeckMesh", frame_deck_mesh, SMALL_VEHICLE_VIS_RANGE_M);
    let mut rear_wheel =
        make_multi_surface_mesh("RearWheelMesh", rear_wheel_mesh, SMALL_VEHICLE_VIS_RANGE_M);
    rear_wheel.set_position(Vector3::new(
        0.0,
        wheel_radius_m,
        rear_axle_z_m - headtube_z_m,
    ));
    frame_deck.add_child(&rear_wheel);

    let crank_pedals = crank_pedals_mesh.map(|cp_mesh| {
        let mut cp =
            make_multi_surface_mesh("CrankPedalsMesh", cp_mesh, SMALL_VEHICLE_VIS_RANGE_M);
        // Tiny tucked pedal crank has negligible shadow contribution; skip shadow cascades.
        cp.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        cp.set_position(Vector3::new(
            BMX_CRANK_POS_M[0],
            BMX_CRANK_POS_M[1],
            BMX_CRANK_POS_M[2] - headtube_z_m,
        ));
        frame_deck.add_child(&cp);
        cp
    });

    whip_pivot.add_child(&frame_deck);
    body.add_child(&whip_pivot);

    body.set_position(pos);
    body.set_rotation(Vector3::new(pitch, yaw, roll));
    root.add_child(&body);

    let shadow_meshes = vec![
        bars_fork.clone(),
        frame_deck.clone(),
        front_wheel.clone(),
        rear_wheel.clone(),
    ];

    Vehicle {
        kind,
        node: body.upcast(),
        collider_rid,
        pos,
        yaw,
        speed: 0.0,
        rail_t: 0.0,
        label,
        mine_origin: pos,
        mine_yaw: yaw,
        mine_progress: 0.0,
        motion: VehicleMotionState {
            visual_pitch_rad: pitch,
            visual_roll_rad: roll,
            ..VehicleMotionState::default()
        },
        train_cars: Vec::new(),
        trick_state: Some(TrickRideState::default()),
        trick_rig: Some(TrickRigNodes {
            bars_fork,
            frame_deck,
            front_wheel,
            rear_wheel,
            crank_pedals,
        }),
        shadow_meshes,
        shadow_enabled: true,
        vis_culled: false,
    }
}

fn make_box_shape(half_extents: [f32; 3]) -> Gd<BoxShape3D> {
    let mut shape = BoxShape3D::new_gd();
    shape.set_size(Vector3::new(
        half_extents[0] * 2.0,
        half_extents[1] * 2.0,
        half_extents[2] * 2.0,
    ));
    shape
}

fn make_vehicle_body(
    name: &str,
    half_extents: [f32; 3],
    shared_shape: Option<&Gd<BoxShape3D>>,
) -> (Gd<AnimatableBody3D>, Rid) {
    let mut body = AnimatableBody3D::new_alloc();
    body.set_name(name);
    // Transforms advance strictly inside `physics_process`, so disable sync_to_physics overhead.
    body.set_sync_to_physics(false);
    body.set_collision_layer(VEHICLE_COLLISION_LAYER);
    body.set_collision_mask(VEHICLE_COLLISION_MASK);

    let mut col = CollisionShape3D::new_alloc();
    col.set_name("Collider");
    match shared_shape {
        Some(shape) => col.set_shape(shape),
        None => {
            let shape = make_box_shape(half_extents);
            col.set_shape(&shape);
        }
    }
    col.set_position(Vector3::new(0.0, half_extents[1], 0.0));
    body.add_child(&col);

    let rid = body.get_rid();
    (body, rid)
}

fn sync_ray_exclude(
    query: &mut Gd<PhysicsRayQueryParameters3D>,
    cache_arr: &mut Array<Rid>,
    last_rid: &mut Option<Rid>,
    rid: Option<Rid>,
) {
    if *last_rid == rid {
        return;
    }
    cache_arr.clear();
    if let Some(r) = rid {
        cache_arr.push(r);
    }
    query.set_exclude(&*cache_arr);
    *last_rid = rid;
}

fn make_vehicle_mesh(
    name: &str,
    mesh: &Gd<ArrayMesh>,
    mat: &Gd<StandardMaterial3D>,
    cast_shadow: bool,
    vis_range_end_m: f32,
) -> Gd<MeshInstance3D> {
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name(name);
    mi.set_mesh(mesh);
    mi.set_material_override(mat);
    mi.set_cast_shadows_setting(if cast_shadow {
        ShadowCastingSetting::ON
    } else {
        ShadowCastingSetting::OFF
    });
    mi.set_visibility_range_end(vis_range_end_m);
    mi
}

#[allow(clippy::too_many_arguments)]
fn spawn_single_mesh_vehicle(
    root: &mut Gd<Node3D>,
    name: &str,
    kind: VehicleKind,
    label: &'static str,
    mesh: &Gd<ArrayMesh>,
    mat: &Gd<StandardMaterial3D>,
    map: &IslandMap,
    pos: Vector3,
    yaw: f32,
    cast_shadow: bool,
) -> Vehicle {
    let half_extents = single_mesh_half_extents_m(kind);
    let (mut body, collider_rid) = make_vehicle_body(name, half_extents, None);
    let mi = make_vehicle_mesh("Mesh", mesh, mat, cast_shadow, SMALL_VEHICLE_VIS_RANGE_M);
    let shadow_meshes = if cast_shadow {
        vec![mi.clone()]
    } else {
        Vec::new()
    };
    body.add_child(&mi);
    body.set_position(pos);
    let (pitch, roll) = if matches!(
        kind,
        VehicleKind::MineCart | VehicleKind::Tractor | VehicleKind::Scooter
    ) {
        sample_terrain_pitch_roll(map, pos.x, pos.z, yaw, 1.1, 0.65)
    } else {
        (0.0, 0.0)
    };
    body.set_rotation(Vector3::new(pitch, yaw, roll));
    root.add_child(&body);
    Vehicle {
        kind,
        node: body.upcast(),
        collider_rid,
        pos,
        yaw,
        speed: 0.0,
        rail_t: 0.0,
        label,
        mine_origin: pos,
        mine_yaw: yaw,
        mine_progress: 0.0,
        motion: VehicleMotionState {
            visual_pitch_rad: pitch,
            visual_roll_rad: roll,
            ..VehicleMotionState::default()
        },
        train_cars: Vec::new(),
        trick_state: None,
        trick_rig: None,
        shadow_meshes,
        shadow_enabled: cast_shadow,
        vis_culled: false,
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_road_vehicle(
    root: &mut Gd<Node3D>,
    name: &str,
    kind: RoadVehicleKind,
    label: &'static str,
    mesh: &Gd<ArrayMesh>,
    collider_shape: &Gd<BoxShape3D>,
    map: &IslandMap,
    x: f32,
    z: f32,
    yaw: f32,
    y_extra_m: f32,
) -> Vehicle {
    let pos = Vector3::new(x, map.height(x, z) + y_extra_m, z);
    let [w, _h, l] = kind.target_dimensions_m();
    let (pitch, roll) = sample_terrain_pitch_roll(map, x, z, yaw, l * 0.35, w * 0.42);
    let (mut body, collider_rid) =
        make_vehicle_body(name, kind.collider_half_extents_m(), Some(collider_shape));

    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name("Mesh");
    mi.set_mesh(mesh);
    // Multi-surface ArrayMesh already binds its 5 stylized materials per surface.
    mi.set_cast_shadows_setting(ShadowCastingSetting::ON);
    mi.set_visibility_range_end(SMALL_VEHICLE_VIS_RANGE_M);
    body.add_child(&mi);
    body.set_position(pos);
    body.set_rotation(Vector3::new(pitch, yaw, roll));
    root.add_child(&body);

    Vehicle {
        kind: VehicleKind::RoadVehicle(kind),
        node: body.upcast(),
        collider_rid,
        pos,
        yaw,
        speed: 0.0,
        rail_t: 0.0,
        label,
        mine_origin: pos,
        mine_yaw: yaw,
        mine_progress: 0.0,
        motion: VehicleMotionState {
            visual_pitch_rad: pitch,
            visual_roll_rad: roll,
            ..VehicleMotionState::default()
        },
        train_cars: Vec::new(),
        trick_state: None,
        trick_rig: None,
        shadow_meshes: vec![mi],
        shadow_enabled: true,
        vis_culled: false,
    }
}

/// Compute world `(x, z)` for showcase slot `(row, col)` (`row` 0=front utility, 1=back retro; `col` 0..6).
/// Staggers the back row by half a column so retro cars peek clearly between front-row trucks from spawn.
pub fn showcase_slot_xz(row: usize, col: usize) -> [f32; 2] {
    let col_offset = if row == 0 { -2.5 } else { -2.0 };
    let lx = (col as f32 + col_offset) * SHOWCASE_COL_STEP_M;
    let lz = if row == 0 {
        SHOWCASE_ROW_STEP_M * 0.5
    } else {
        -SHOWCASE_ROW_STEP_M * 0.5
    };
    let (sy, cy) = SHOWCASE_LOT_YAW_RAD.sin_cos();
    let wx = SHOWCASE_ANCHOR_XZ[0] + lx * cy + lz * sy;
    let wz = SHOWCASE_ANCHOR_XZ[1] - lx * sy + lz * cy;
    [wx, wz]
}

fn landmark_local_xz_yaw(id: LandmarkId, lx: f32, lz: f32, dyaw: f32) -> (f32, f32, f32) {
    let sp = id.spec();
    let (sy, cy) = sp.yaw.sin_cos();
    let wx = sp.x + lx * cy + lz * sy;
    let wz = sp.z - lx * sy + lz * cy;
    (wx, wz, sp.yaw + dyaw)
}

fn ground_apron_pos(
    map: &IslandMap,
    id: LandmarkId,
    dx: f32,
    dz: f32,
    y_offset: f32,
) -> (Vector3, f32) {
    let sp = id.spec();
    let x = sp.x + dx;
    let z = sp.z + dz;
    (Vector3::new(x, map.height(x, z) + y_offset, z), sp.yaw)
}

fn river_kayak_spawn(map: &IslandMap, target_x: f32, target_z: f32) -> (Vector3, f32) {
    let (pt, dir) = nearest_point_and_tangent(&map.river_main, target_x, target_z);
    let ws = map.water_surface_at(pt[0], pt[1]);
    let water_y = if ws.body_kind != WaterBodyKind::None {
        ws.surface_y_m
    } else {
        map.river_water_y(pt[0], pt[1]).max(SEA_LEVEL)
    };
    let y = water_y + KAYAK_WATERLINE_OFFSET_M;
    let yaw = dir[0].atan2(dir[1]);
    (Vector3::new(pt[0], y, pt[1]), yaw)
}

fn harbor_speedboat_spawn(map: &IslandMap) -> (Vector3, f32) {
    let marina = LandmarkId::BoardwalkMarina.spec();
    let mut offset = SPEEDBOAT_MIN_OFFSET_M;
    let mut chosen_x = marina.x + SPEEDBOAT_MAX_OFFSET_M;
    while offset <= SPEEDBOAT_MAX_OFFSET_M {
        let candidate_x = marina.x + offset;
        if map.land_mask(candidate_x, marina.z) < SPEEDBOAT_BAY_OPEN_MASK {
            chosen_x = candidate_x;
            break;
        }
        offset += SPEEDBOAT_SEARCH_STEP_M;
    }
    let pos = Vector3::new(chosen_x, SEA_LEVEL + SPEEDBOAT_WATERLINE_OFFSET_M, marina.z);
    (pos, 0.0)
}

fn sample_terrain_pitch_roll(
    map: &IslandMap,
    x: f32,
    z: f32,
    yaw: f32,
    half_len_m: f32,
    half_wid_m: f32,
) -> (f32, f32) {
    let (sy, cy) = yaw.sin_cos();
    let fx = sy;
    let fz = cy;
    let lx = cy;
    let lz = -sy;

    let h_fwd = map.height(x + fx * half_len_m, z + fz * half_len_m);
    let h_back = map.height(x - fx * half_len_m, z - fz * half_len_m);
    let h_left = map.height(x + lx * half_wid_m, z + lz * half_wid_m);
    let h_right = map.height(x - lx * half_wid_m, z - lz * half_wid_m);

    // Positive pitch tilts +Z nose downward; positive roll tilts +X left side upward.
    let pitch = -((h_fwd - h_back).atan2((half_len_m * 2.0).max(0.5)))
        .clamp(-MAX_TERRAIN_TILT_RAD, MAX_TERRAIN_TILT_RAD);
    let roll = ((h_left - h_right).atan2((half_wid_m * 2.0).max(0.5)))
        .clamp(-MAX_TERRAIN_TILT_RAD, MAX_TERRAIN_TILT_RAD);
    (pitch, roll)
}

impl VehicleWorld {
    /// Build all island vehicles: rail trains, watercraft, specialty vehicles, the 12-vehicle
    /// Spawn Auto Showcase Lot, upgraded canonical Golf Carts, 10 thematic landmark vehicles,
    /// and the autonomous 55-vehicle island road traffic simulation.
    pub fn new(
        parent: &mut Gd<Node3D>,
        map: &IslandMap,
        mats: &MaterialPalette,
        mesh_cache: &MeshCache,
    ) -> Self {
        let mut root = Node3D::new_alloc();
        root.set_name("Vehicles");
        parent.add_child(&root);

        // Compile each of the 12 stylized road vehicle meshes and shared box colliders once.
        let material_set = VehicleMaterialSet::new();
        let road_meshes: [Gd<ArrayMesh>; RoadVehicleKind::COUNT] = std::array::from_fn(|i| {
            let kind = RoadVehicleKind::ALL[i];
            let set = build_road_vehicle_mesh_set(kind);
            material_set.build_array_mesh(&set)
        });
        let road_collider_shapes: [Gd<BoxShape3D>; RoadVehicleKind::COUNT] =
            std::array::from_fn(|i| {
                let kind = RoadVehicleKind::ALL[i];
                make_box_shape(kind.collider_half_extents_m())
            });

        // Build & cache articulated trick ride meshes and shared colliders once.
        let scooter_parts = build_trick_scooter_parts();
        let scooter_meshes = TrickScooterMeshes {
            frame_deck: material_set.build_array_mesh(&scooter_parts.frame_deck),
            bars_fork: material_set.build_array_mesh(&scooter_parts.bars_fork),
            front_wheel: material_set.build_array_mesh(&scooter_parts.front_wheel),
            rear_wheel: material_set.build_array_mesh(&scooter_parts.rear_wheel),
        };
        let scooter_shape = make_box_shape(SCOOTER_COLLIDER_HALF_EXTENTS_M);

        let bmx_parts = build_bmx_bike_parts();
        let bmx_meshes = BmxBikeMeshes {
            frame: material_set.build_array_mesh(&bmx_parts.frame),
            bars_fork: material_set.build_array_mesh(&bmx_parts.bars_fork),
            crank_pedals: material_set.build_array_mesh(&bmx_parts.crank_pedals),
            front_wheel: material_set.build_array_mesh(&bmx_parts.front_wheel),
            rear_wheel: material_set.build_array_mesh(&bmx_parts.rear_wheel),
        };
        let bmx_shape = make_box_shape(BMX_COLLIDER_HALF_EXTENTS_M);

        let vcl = &mats.vertex_color_lit;
        let mut vehicles = Vec::with_capacity(32);

        // 1-2) Island Loop & Megalopolis multi-car express trains.
        let mut rail_festive_banners: [Vec<Gd<Node3D>>; 2] = [Vec::new(), Vec::new()];
        let (main_train, main_banners) = Self::spawn_train(
            &mut root,
            RailLoopId::MainLoop,
            0.02,
            map,
            mats,
            mesh_cache,
        );
        rail_festive_banners[rail_loop_index(RailLoopId::MainLoop)] = main_banners;
        vehicles.push(main_train);

        let (mega_train, mega_banners) = Self::spawn_train(
            &mut root,
            RailLoopId::MegalopolisLoop,
            0.15,
            map,
            mats,
            mesh_cache,
        );
        rail_festive_banners[rail_loop_index(RailLoopId::MegalopolisLoop)] = mega_banners;
        vehicles.push(mega_train);

        // 3) Mine Cart at Historic Cave & Mine Tour.
        let (mine_origin, mine_yaw) =
            ground_apron_pos(map, LandmarkId::HistoricCaveMine, 0.0, 0.0, 0.6);
        vehicles.push(spawn_single_mesh_vehicle(
            &mut root,
            "MineCart",
            VehicleKind::MineCart,
            "Mine Cart",
            &mesh_cache.vehicle_mine_cart,
            vcl,
            map,
            mine_origin,
            mine_yaw,
            true,
        ));

        // 4) Canonical Golf Cart #1 at Community Golf Course Clubhouse.
        let golf_spec = LandmarkId::GolfCourseClubhouse.spec();
        vehicles.push(spawn_road_vehicle(
            &mut root,
            "GolfCart",
            RoadVehicleKind::GolfCart,
            "Golf Cart",
            &road_meshes[RoadVehicleKind::GolfCart.index()],
            &road_collider_shapes[RoadVehicleKind::GolfCart.index()],
            map,
            golf_spec.x + 8.0,
            golf_spec.z + 14.0,
            golf_spec.yaw,
            0.0,
        ));

        // 5) Canonical Golf Cart #2 ("Neighborhood Cart") at Suburban Skate Park apron.
        let skate_spec = LandmarkId::SuburbanSkatePark.spec();
        vehicles.push(spawn_road_vehicle(
            &mut root,
            "NeighborhoodCart",
            RoadVehicleKind::GolfCart,
            "Neighborhood Cart",
            &road_meshes[RoadVehicleKind::GolfCart.index()],
            &road_collider_shapes[RoadVehicleKind::GolfCart.index()],
            map,
            skate_spec.x + 16.0,
            skate_spec.z + 18.0,
            skate_spec.yaw,
            0.0,
        ));

        // 6-7) River Kayaks.
        let k_spec = LandmarkId::RiverKayakPicnic.spec();
        let (k_pos, k_yaw) = river_kayak_spawn(map, k_spec.x, k_spec.z);
        vehicles.push(spawn_single_mesh_vehicle(
            &mut root,
            "RiverKayak",
            VehicleKind::RiverKayak,
            "River Kayak",
            &mesh_cache.vehicle_river_kayak,
            vcl,
            map,
            k_pos,
            k_yaw,
            false,
        ));
        let (uk_pos, uk_yaw) =
            river_kayak_spawn(map, UPPER_KAYAK_SEARCH_XZ[0], UPPER_KAYAK_SEARCH_XZ[1]);
        vehicles.push(spawn_single_mesh_vehicle(
            &mut root,
            "UpperRiverKayak",
            VehicleKind::RiverKayak,
            "Upper River Kayak",
            &mesh_cache.vehicle_river_kayak,
            vcl,
            map,
            uk_pos,
            uk_yaw,
            false,
        ));

        // 8) Farm Tractor at Country Fairground apron.
        let (tr_pos, tr_yaw) =
            ground_apron_pos(map, LandmarkId::CountryFairground, 18.0, 16.0, 0.2);
        vehicles.push(spawn_single_mesh_vehicle(
            &mut root,
            "FarmTractor",
            VehicleKind::Tractor,
            "Farm Tractor",
            &mesh_cache.vehicle_farm_tractor,
            vcl,
            map,
            tr_pos,
            tr_yaw,
            true,
        ));

        // 9) Harbor Speedboat offshore of Boardwalk Marina.
        let (sb_pos, sb_yaw) = harbor_speedboat_spawn(map);
        vehicles.push(spawn_single_mesh_vehicle(
            &mut root,
            "HarborSpeedboat",
            VehicleKind::Speedboat,
            "Harbor Speedboat",
            &mesh_cache.vehicle_harbor_speedboat,
            vcl,
            map,
            sb_pos,
            sb_yaw,
            false,
        ));

        // 10) City Moped at Peri-Urban Food Truck Park apron.
        let (sc_pos, sc_yaw) =
            ground_apron_pos(map, LandmarkId::FoodTruckPlaza, -14.0, 16.0, 0.15);
        vehicles.push(spawn_single_mesh_vehicle(
            &mut root,
            "CityMoped",
            VehicleKind::Scooter,
            "City Moped",
            &mesh_cache.vehicle_city_moped,
            vcl,
            map,
            sc_pos,
            sc_yaw,
            true,
        ));

        // 11-22) Curated 12-Vehicle Island Auto Showcase Lot right near AppleOrchardMarket spawn.
        for (col, &kind) in RoadVehicleKind::UTILITY_SIX.iter().enumerate() {
            let [wx, wz] = showcase_slot_xz(0, col);
            vehicles.push(spawn_road_vehicle(
                &mut root,
                &format!("Showcase_{}", kind.slug()),
                kind,
                kind.display_name(),
                &road_meshes[kind.index()],
                &road_collider_shapes[kind.index()],
                map,
                wx,
                wz,
                SHOWCASE_VEHICLE_YAW_RAD,
                0.0,
            ));
        }
        for (col, &kind) in RoadVehicleKind::RETRO_SIX.iter().enumerate() {
            let [wx, wz] = showcase_slot_xz(1, col);
            vehicles.push(spawn_road_vehicle(
                &mut root,
                &format!("Showcase_{}", kind.slug()),
                kind,
                kind.display_name(),
                &road_meshes[kind.index()],
                &road_collider_shapes[kind.index()],
                map,
                wx,
                wz,
                SHOWCASE_VEHICLE_YAW_RAD,
                0.0,
            ));
        }

        // 23-32) Thematic secondary island landmark placements (verified clear aprons).
        let thematic: [(LandmarkId, f32, f32, f32, f32, RoadVehicleKind, &str); 10] = [
            (LandmarkId::RedBarnWindmill, -10.0, 20.0, 0.0, 0.0, RoadVehicleKind::RedVintagePickup, "BarnPickup"),
            (LandmarkId::PineRidgeCampground, -6.0, 19.0, 0.0, 0.0, RoadVehicleKind::CamperVan, "CampgroundCamper"),
            (LandmarkId::BoardwalkMarina, 4.0, -14.0, 0.0, 0.0, RoadVehicleKind::CamperVan, "MarinaCamper"),
            (LandmarkId::StripMall, 15.0, 12.5, 0.12, 0.0, RoadVehicleKind::PoliceSuv, "StripMallPolice"),
            (LandmarkId::StripMall, -17.0, 13.5, 0.12, 0.0, RoadVehicleKind::GarbageTruck, "StripMallGarbage"),
            (LandmarkId::CulDeSacsPools, -8.5, -4.5, 0.14, 0.65, RoadVehicleKind::CompactBlueSedan, "CulDeSacSedan"),
            (LandmarkId::CulDeSacsPools, 8.5, -4.5, 0.14, -0.65, RoadVehicleKind::MintConvertible, "CulDeSacConvertible"),
            (LandmarkId::ClockTowerPlaza, 0.0, 18.0, 0.0, 0.0, RoadVehicleKind::YellowRetroTaxi, "ClockTowerTaxi"),
            (LandmarkId::CityArtMuseum, -18.5, 6.0, 0.0, 0.0, RoadVehicleKind::FireTruck, "MuseumFireTruck"),
            (LandmarkId::CarnivalPier, 10.0, 22.0, 0.0, 0.0, RoadVehicleKind::IceCreamTruck, "PierIceCream"),
        ];
        for (lm, lx, lz, y_extra, dyaw, kind, name) in thematic {
            let (wx, wz, yaw) = landmark_local_xz_yaw(lm, lx, lz, dyaw);
            vehicles.push(spawn_road_vehicle(
                &mut root,
                name,
                kind,
                kind.display_name(),
                &road_meshes[kind.index()],
                &road_collider_shapes[kind.index()],
                map,
                wx,
                wz,
                yaw,
                y_extra,
            ));
        }

        // 33-36) Articulated Trick Scooter & BMX Bike pairs at Apple Orchard Market and Suburban Skate Park.
        let trick_placements: [(LandmarkId, f32, f32, f32, f32, bool, &str); 4] = [
            (
                LandmarkId::AppleOrchardMarket,
                ORCHARD_SCOOTER_LOCAL_XZ_DYAW.0,
                ORCHARD_SCOOTER_LOCAL_XZ_DYAW.1,
                0.0,
                ORCHARD_SCOOTER_LOCAL_XZ_DYAW.2,
                true,
                "OrchardTrickScooter",
            ),
            (
                LandmarkId::AppleOrchardMarket,
                ORCHARD_BMX_LOCAL_XZ_DYAW.0,
                ORCHARD_BMX_LOCAL_XZ_DYAW.1,
                0.0,
                ORCHARD_BMX_LOCAL_XZ_DYAW.2,
                false,
                "OrchardBmxBike",
            ),
            (
                LandmarkId::SuburbanSkatePark,
                SKATE_PARK_SCOOTER_LOCAL_XZ_DYAW.0,
                SKATE_PARK_SCOOTER_LOCAL_XZ_DYAW.1,
                SKATE_PARK_DECK_Y_M,
                SKATE_PARK_SCOOTER_LOCAL_XZ_DYAW.2,
                true,
                "SkateParkTrickScooter",
            ),
            (
                LandmarkId::SuburbanSkatePark,
                SKATE_PARK_BMX_LOCAL_XZ_DYAW.0,
                SKATE_PARK_BMX_LOCAL_XZ_DYAW.1,
                SKATE_PARK_DECK_Y_M,
                SKATE_PARK_BMX_LOCAL_XZ_DYAW.2,
                false,
                "SkateParkBmxBike",
            ),
        ];
        for (lm, lx, lz, y_extra, dyaw, is_scooter, name) in trick_placements {
            let (wx, wz, yaw) = landmark_local_xz_yaw(lm, lx, lz, dyaw);
            if is_scooter {
                vehicles.push(spawn_trick_ride(
                    &mut root,
                    name,
                    VehicleKind::TrickScooter,
                    "Trick Scooter",
                    &scooter_shape,
                    SCOOTER_COLLIDER_HALF_EXTENTS_M,
                    SCOOTER_HEADTUBE_Z_M,
                    SCOOTER_WHEEL_RADIUS_M,
                    SCOOTER_FRONT_AXLE_Z_M,
                    SCOOTER_REAR_AXLE_Z_M,
                    &scooter_meshes.bars_fork,
                    &scooter_meshes.frame_deck,
                    &scooter_meshes.front_wheel,
                    &scooter_meshes.rear_wheel,
                    None,
                    map,
                    wx,
                    wz,
                    yaw,
                    y_extra,
                ));
            } else {
                vehicles.push(spawn_trick_ride(
                    &mut root,
                    name,
                    VehicleKind::BmxBike,
                    "BMX Bike",
                    &bmx_shape,
                    BMX_COLLIDER_HALF_EXTENTS_M,
                    BMX_HEADTUBE_Z_M,
                    BMX_WHEEL_RADIUS_M,
                    BMX_FRONT_AXLE_Z_M,
                    BMX_REAR_AXLE_Z_M,
                    &bmx_meshes.bars_fork,
                    &bmx_meshes.frame,
                    &bmx_meshes.front_wheel,
                    &bmx_meshes.rear_wheel,
                    Some(&bmx_meshes.crank_pedals),
                    map,
                    wx,
                    wz,
                    yaw,
                    y_extra,
                ));
            }
        }

        let traffic_sim = RoadTrafficSim::new(map);
        let traffic_count = traffic_sim.vehicles().len();
        let mut wall_ray_query = PhysicsRayQueryParameters3D::new_gd();
        wall_ray_query.set_collision_mask(VEHICLE_BUMPER_MASK);
        let mut surface_ray_query = PhysicsRayQueryParameters3D::new_gd();
        surface_ray_query.set_collision_mask(VEHICLE_SURFACE_MASK);
        surface_ray_query.set_hit_from_inside(false);

        let rail_luts = [
            RailLoopLut::build(map, RailLoopId::MainLoop),
            RailLoopLut::build(map, RailLoopId::MegalopolisLoop),
        ];

        Self {
            root,
            vehicles,
            material_set,
            road_meshes,
            road_collider_shapes,
            traffic_sim,
            traffic_nodes: (0..traffic_count).map(|_| None).collect(),
            traffic_pool: std::array::from_fn(|_| Vec::new()),
            next_traffic_pool_seq: 0,
            active_traffic_visuals: 0,
            active_mounted_traffic: None,
            prev_mounted_idx: None,
            hijacked_motion: VehicleMotionState::default(),
            hijacked_visual_pose: None,
            coasting_traffic: None,
            elapsed_secs: 0.0,
            rider_elapsed_secs: 0.0,
            rail_luts,
            rail_schedule_states: [RailScheduleState::OnTime; 2],
            rail_festive_banners,
            wall_ray_query,
            wall_exclude_arr: Array::new(),
            wall_last_excluded_rid: None,
            surface_ray_query,
            surface_exclude_arr: Array::new(),
            surface_last_excluded_rid: None,
            obstacle_scratch: Vec::with_capacity(64),
            hazard_positions: Vec::with_capacity(traffic_count + 32),
        }
    }

    /// Borrow the shared compiled multi-surface `ArrayMesh` for any [`RoadVehicleKind`].
    pub fn road_vehicle_mesh(&self, kind: RoadVehicleKind) -> &Gd<ArrayMesh> {
        &self.road_meshes[kind.index()]
    }

    /// Borrow the shared 5-material stylized vehicle PBR set (for startup shader prewarm).
    pub fn material_set(&self) -> &VehicleMaterialSet {
        &self.material_set
    }

    /// Total number of autonomous road traffic vehicles simulated across the island.
    pub fn traffic_vehicle_count(&self) -> usize {
        self.traffic_sim.vehicles().len()
    }

    /// Number of autonomous road traffic vehicles currently instantiated as `MeshInstance3D` nodes.
    pub fn active_traffic_visual_count(&self) -> usize {
        self.active_traffic_visuals
    }

    /// Cumulative distance driven across all road traffic vehicles in meters.
    pub fn total_traffic_distance_m(&self) -> f32 {
        self.traffic_sim.total_distance_m()
    }

    /// Reused slice of active moving vehicle world positions `[x, y, z]` so pedestrians step aside.
    pub fn traffic_hazard_positions(&self) -> &[[f32; 3]] {
        &self.hazard_positions
    }

    /// Return the collider `Rid` of `idx` so the spring-arm camera skips the mounted vehicle.
    pub fn mounted_vehicle_rid(&self, idx: usize) -> Option<Rid> {
        if let Some(v) = self.vehicles.get(idx) {
            return Some(v.collider_rid);
        }
        let t_idx = idx.checked_sub(self.vehicles.len())?;
        self.traffic_nodes
            .get(t_idx)
            .and_then(|slot| slot.as_ref().map(|s| s.collider_rid))
    }

    /// Populate `out` with every collider `Rid` belonging to mounted vehicle `idx` (including all
    /// `RailTrain` passenger cars) so the orbit camera never snags on trailing cars.
    pub fn mounted_vehicle_rids(&self, idx: usize, out: &mut Vec<Rid>) {
        out.clear();
        if let Some(v) = self.vehicles.get(idx) {
            out.push(v.collider_rid);
            for car in &v.train_cars {
                out.push(car.rid);
            }
            return;
        }
        if let Some(t_idx) = idx.checked_sub(self.vehicles.len())
            && let Some(rid) = self
                .traffic_nodes
                .get(t_idx)
                .and_then(|slot| slot.as_ref().map(|s| s.collider_rid))
        {
            out.push(rid);
        }
    }

    /// Set the canonical timetable/mood state for `loop_id`, toggling festive banners in O(1).
    pub fn set_rail_schedule_state(&mut self, loop_id: RailLoopId, state: RailScheduleState) {
        let idx = rail_loop_index(loop_id);
        self.rail_schedule_states[idx] = state;
        let show_festive = state == RailScheduleState::DerailedFestive;
        for banner_root in &mut self.rail_festive_banners[idx] {
            if banner_root.is_instance_valid() {
                banner_root.set_visible(show_festive);
            }
        }
        let (speed_mps, _) = compute_rail_train_motion(state, self.elapsed_secs);
        if let Some(train) = self
            .vehicles
            .iter_mut()
            .find(|v| v.kind == VehicleKind::RailTrain(loop_id))
        {
            train.speed = speed_mps;
        }
    }

    /// Return the current canonical [`RailScheduleState`] for `loop_id`.
    pub fn rail_schedule_state(&self, loop_id: RailLoopId) -> RailScheduleState {
        self.rail_schedule_states[rail_loop_index(loop_id)]
    }

    /// Return the current longitudinal speed (`m/s`) for the train on `loop_id`.
    pub fn rail_train_speed_mps(&self, loop_id: RailLoopId) -> f32 {
        self.vehicles
            .iter()
            .find(|v| v.kind == VehicleKind::RailTrain(loop_id))
            .map(|v| v.speed)
            .unwrap_or_else(|| {
                compute_rail_train_motion(self.rail_schedule_state(loop_id), self.elapsed_secs).0
            })
    }

    fn build_car_festive_banners(
        car_idx: usize,
        mats: &MaterialPalette,
        mesh_cache: &MeshCache,
    ) -> Gd<Node3D> {
        let mut festive_root = Node3D::new_alloc();
        festive_root.set_name(&format!("FestiveBanners_{car_idx}"));
        festive_root.set_visible(false);

        let flag_mats = [
            &mats.pastel_coral,
            &mats.pastel_yellow,
            &mats.pastel_mint,
            &mats.pastel_blue,
            &mats.carnival_stripe,
            &mats.gold,
        ];
        let roof_offsets_z = [-2.6_f32, 0.0, 2.6];

        for (r_idx, &dz) in roof_offsets_z.iter().enumerate() {
            let mat = flag_mats[(car_idx * 3 + r_idx) % flag_mats.len()];
            let mut pennant = make_vehicle_mesh(
                &format!("RoofFlag_{car_idx}_{r_idx}"),
                &mesh_cache.box_unit,
                mat,
                false,
                TRAIN_VIS_RANGE_M,
            );
            pennant.set_position(Vector3::new(0.0, RAIL_FESTIVE_ROOF_Y_M, dz));
            pennant.set_scale(Vector3::new(0.85, 0.48, 0.12));
            let tilt = if (car_idx + r_idx) % 2 == 0 { 0.18 } else { -0.18 };
            pennant.set_rotation(Vector3::new(0.0, 0.25 * tilt, tilt));
            festive_root.add_child(&pennant);
        }

        for (s_idx, side) in [-1.0_f32, 1.0_f32].iter().enumerate() {
            let mat = flag_mats[(car_idx * 2 + s_idx + 1) % flag_mats.len()];
            let mut streamer = make_vehicle_mesh(
                &format!("SideFlag_{car_idx}_{s_idx}"),
                &mesh_cache.box_unit,
                mat,
                false,
                TRAIN_VIS_RANGE_M,
            );
            streamer.set_position(Vector3::new(
                side * RAIL_FESTIVE_SIDE_X_M,
                RAIL_FESTIVE_SIDE_Y_M,
                0.0,
            ));
            streamer.set_scale(Vector3::new(0.08, 0.52, 2.8));
            streamer.set_rotation(Vector3::new(0.08 * side, 0.0, 0.0));
            festive_root.add_child(&streamer);
        }

        festive_root
    }

    fn spawn_train(
        root: &mut Gd<Node3D>,
        loop_id: RailLoopId,
        start_t: f32,
        map: &IslandMap,
        mats: &MaterialPalette,
        mesh_cache: &MeshCache,
    ) -> (Vehicle, Vec<Gd<Node3D>>) {
        let vcl = &mats.vertex_color_lit;
        let loop_len_m = map.rail_loop_length(loop_id).max(100.0);
        let mut train = Node3D::new_alloc();
        train.set_name(&format!("Train_{loop_id:?}"));

        let (mut loco_body, loco_rid) =
            make_vehicle_body("Locomotive", TRAIN_LOCO_HALF_EXTENTS_M, None);
        let loco_mesh = make_vehicle_mesh(
            "Mesh",
            &mesh_cache.vehicle_train_loco,
            vcl,
            true,
            TRAIN_VIS_RANGE_M,
        );
        loco_body.add_child(&loco_mesh);
        let mut banners = Vec::with_capacity(TRAIN_CAR_COUNT + 1);
        let loco_banners = Self::build_car_festive_banners(0, mats, mesh_cache);
        loco_body.add_child(&loco_banners);
        banners.push(loco_banners);
        train.add_child(&loco_body);

        let (pos, yaw, pitch) = sample_train_pose(map, loop_id, start_t);
        train.set_position(pos);
        train.set_rotation(Vector3::new(pitch, yaw, 0.0));
        root.add_child(&train);

        // Passenger cars live as world-space siblings under `root` so each car tracks the curved rail spline independently.
        let shared_car_shape = make_box_shape(TRAIN_CAR_HALF_EXTENTS_M);
        let mut train_cars = Vec::with_capacity(TRAIN_CAR_COUNT);
        for c in 1..=TRAIN_CAR_COUNT {
            let (mut car_body, car_rid) = make_vehicle_body(
                &format!("Train_{loop_id:?}_PassengerCar_{c}"),
                TRAIN_CAR_HALF_EXTENTS_M,
                Some(&shared_car_shape),
            );
            let car_mesh = make_vehicle_mesh(
                "Mesh",
                &mesh_cache.vehicle_train_car,
                vcl,
                false,
                TRAIN_VIS_RANGE_M,
            );
            car_body.add_child(&car_mesh);
            let car_banners = Self::build_car_festive_banners(c, mats, mesh_cache);
            car_body.add_child(&car_banners);
            banners.push(car_banners);

            let car_t = rail_car_t(start_t, c, loop_len_m);
            let (cpos, cyaw, cpitch) = sample_train_pose(map, loop_id, car_t);
            car_body.set_position(cpos);
            car_body.set_rotation(Vector3::new(cpitch, cyaw, 0.0));
            root.add_child(&car_body);
            train_cars.push(TrainCar {
                body: car_body,
                rid: car_rid,
            });
        }

        (
            Vehicle {
                kind: VehicleKind::RailTrain(loop_id),
                node: train,
                collider_rid: loco_rid,
                pos,
                yaw,
                speed: RAIL_ON_TIME_SPEED_MPS,
                rail_t: start_t,
                label: match loop_id {
                    RailLoopId::MainLoop => "Island Loop Train",
                    RailLoopId::MegalopolisLoop => "Peninsula Train",
                },
                mine_origin: Vector3::ZERO,
                mine_yaw: yaw,
                mine_progress: 0.0,
                motion: VehicleMotionState::default(),
                train_cars,
                trick_state: None,
                trick_rig: None,
                shadow_meshes: vec![loco_mesh],
                shadow_enabled: true,
                vis_culled: false,
            },
            banners,
        )
    }

    /// Return `true` when `idx` refers to an articulated `TrickScooter` or `BmxBike`.
    pub fn is_trick_ride_idx(&self, idx: usize) -> bool {
        matches!(
            self.vehicles.get(idx).map(|v| v.kind),
            Some(VehicleKind::TrickScooter | VehicleKind::BmxBike)
        )
    }

    /// Find the nearest vehicle matching `label` relative to `near_pos` (case-sensitive exact match).
    pub fn find_nearest_index_by_label(&self, near_pos: Vector3, label: &str) -> Option<usize> {
        let mut best: Option<(usize, f32)> = None;
        for (i, v) in self.vehicles.iter().enumerate() {
            if v.label == label {
                let d_sq = (v.pos - near_pos).length_squared();
                if best.is_none_or(|b| d_sq < b.1) {
                    best = Some((i, d_sq));
                }
            }
        }
        best.map(|b| b.0)
    }

    /// Snapshot collider class, layer, transform, and speed of `idx` for verification checks.
    pub fn vehicle_debug_info(&self, idx: usize) -> Option<VehicleDebugInfo> {
        let v = self.vehicles.get(idx)?;
        let node_class = v.node.get_class().to_string();
        let collision_layer = v
            .node
            .clone()
            .try_cast::<AnimatableBody3D>()
            .ok()
            .map(|b| b.get_collision_layer())
            .unwrap_or(0);
        Some(VehicleDebugInfo {
            node_class,
            collision_layer,
            pos: v.pos,
            rot: if v.node.is_instance_valid() {
                v.node.get_rotation()
            } else {
                Vector3::ZERO
            },
            speed: v.speed,
            label: v.label,
        })
    }

    /// Return `(vehicle_vel, right_side_dir)` for giving the ferret a clean momentum hop on dismount.
    pub fn mounted_dismount_velocity(&self, idx: usize) -> (Vector3, Vector3) {
        if let Some(v) = self.vehicles.get(idx) {
            let fwd = Vector3::new(v.yaw.sin(), 0.0, v.yaw.cos());
            let vel = fwd * v.speed + Vector3::new(0.0, v.motion.vel_y_mps, 0.0);
            let right = fwd.cross(Vector3::UP);
            let right_dir = if right.length_squared() > 1e-4 {
                right.normalized()
            } else {
                Vector3::RIGHT
            };
            return (vel, right_dir);
        }
        let hero_count = self.vehicles.len();
        if let Some(t_idx) = idx.checked_sub(hero_count)
            && let Some(tv) = self.traffic_sim.vehicles().get(t_idx)
        {
            let fwd = Vector3::new(tv.yaw_rad.sin(), 0.0, tv.yaw_rad.cos());
            let vel = fwd * tv.speed_mps + Vector3::new(0.0, self.hijacked_motion.vel_y_mps, 0.0);
            let right = fwd.cross(Vector3::UP);
            let right_dir = if right.length_squared() > 1e-4 {
                right.normalized()
            } else {
                Vector3::RIGHT
            };
            return (vel, right_dir);
        }
        (Vector3::ZERO, Vector3::RIGHT)
    }

    /// Advance all hero/showcase/landmark vehicles and autonomous road traffic for one fixed tick.
    ///
    /// Accepts separate `rider_dt` (applied strictly to the player's mounted vehicle) and
    /// `world_dt` (`0.0` during Time Stop, keeping unmounted vehicles, trains, ghost-coasting, and
    /// autonomous road traffic frozen/dilated independently of the rider).
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        rider_dt: f32,
        world_dt: f32,
        map: &IslandMap,
        focus_pos: Vector3,
        mounted_idx: Option<usize>,
        throttle: f32,
        steer: f32,
        handbrake: bool,
        trick_input: TrickInput,
        pedestrian_obstacles: &[[f32; 3]],
        world_host: &Gd<Node3D>,
    ) -> VehicleStepResult {
        let rider_dt = sanitize_vehicle_dt(rider_dt);
        let world_dt = if world_dt.is_finite() && world_dt > 0.0 {
            sanitize_vehicle_dt(world_dt)
        } else {
            0.0
        };
        let throttle = if throttle.is_finite() {
            throttle.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let steer = if steer.is_finite() {
            steer.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        self.elapsed_secs += world_dt;
        self.rider_elapsed_secs += rider_dt;
        let world_elapsed_secs = self.elapsed_secs;
        let rider_elapsed_secs = self.rider_elapsed_secs;

        let mut result = VehicleStepResult::default();
        let hero_count = self.vehicles.len();

        // Arm ghost-coasting when the player dismounts a moving hero/showcase vehicle.
        if self.prev_mounted_idx != mounted_idx {
            if let Some(prev_idx) = self.prev_mounted_idx
                && prev_idx < hero_count
                && let Some(v) = self.vehicles.get_mut(prev_idx)
            {
                v.motion.arm_ghost_coast(v.speed);
            }
            self.prev_mounted_idx = mounted_idx;
        }

        // 1. Sync hijack/release state for road traffic vehicles (`mounted_idx >= hero_count`).
        let desired_mounted_traffic = mounted_idx
            .and_then(|idx| idx.checked_sub(hero_count))
            .filter(|&t_idx| t_idx < self.traffic_sim.vehicles().len());
        if self.active_mounted_traffic != desired_mounted_traffic {
            if let Some(prev) = self.active_mounted_traffic.take() {
                let prev_speed = self
                    .traffic_sim
                    .vehicles()
                    .get(prev)
                    .map(|tv| tv.speed_mps)
                    .unwrap_or(0.0);
                let mut coast_motion = self.hijacked_motion;
                coast_motion.arm_ghost_coast(prev_speed);
                if coast_motion.is_ghost_coasting() && desired_mounted_traffic != Some(prev) {
                    if let Some((old_idx, _, _)) = self.coasting_traffic.take()
                        && old_idx != prev
                    {
                        self.traffic_sim.set_hijacked(old_idx, false);
                    }
                    let pose = self.hijacked_visual_pose.unwrap_or_default();
                    self.coasting_traffic = Some((prev, coast_motion, pose));
                } else {
                    self.traffic_sim.set_hijacked(prev, false);
                }
                self.hijacked_visual_pose = None;
            }
            if let Some(next) = desired_mounted_traffic {
                if let Some((old_idx, old_motion, _)) = self.coasting_traffic.take() {
                    if old_idx == next {
                        self.hijacked_motion = old_motion;
                        self.hijacked_motion.ghost_coast_secs = 0.0;
                    } else {
                        self.traffic_sim.set_hijacked(old_idx, false);
                        self.hijacked_motion = VehicleMotionState::default();
                    }
                } else {
                    self.hijacked_motion = VehicleMotionState::default();
                }
                self.traffic_sim.set_hijacked(next, true);
                self.active_mounted_traffic = Some(next);
            }
        }

        // 2. Step hero, showcase, and landmark-parked vehicles.
        let wall_query = &mut self.wall_ray_query;
        let wall_exclude = &mut self.wall_exclude_arr;
        let wall_last_excl = &mut self.wall_last_excluded_rid;
        let surface_query = &mut self.surface_ray_query;
        let surface_exclude = &mut self.surface_exclude_arr;
        let surface_last_excl = &mut self.surface_last_excluded_rid;
        let rail_schedule_states = self.rail_schedule_states;
        let rail_luts = &self.rail_luts;
        for (i, v) in self.vehicles.iter_mut().enumerate() {
            let is_ridden = mounted_idx == Some(i);
            let veh_dt = if is_ridden { rider_dt } else { world_dt };
            let veh_elapsed = if is_ridden {
                rider_elapsed_secs
            } else {
                world_elapsed_secs
            };
            match v.kind {
                VehicleKind::RailTrain(loop_id) => {
                    let loop_idx = rail_loop_index(loop_id);
                    let state = rail_schedule_states[loop_idx];
                    if world_dt > 0.0 {
                        let (speed_mps, roll_sway_rad) =
                            compute_rail_train_motion(state, world_elapsed_secs);
                        v.speed = speed_mps;
                        let lut = &rail_luts[loop_idx];
                        v.rail_t = (v.rail_t + (v.speed * world_dt) / lut.length_m).rem_euclid(1.0);
                        let (pos, yaw, pitch) = lut.sample(v.rail_t);
                        v.pos = pos;
                        v.yaw = yaw;
                        v.motion.visual_pitch_rad = pitch;
                        v.motion.visual_roll_rad = roll_sway_rad;
                        if v.node.is_instance_valid() {
                            v.node.set_position(v.pos);
                            v.node.set_rotation(Vector3::new(pitch, v.yaw, roll_sway_rad));
                        }
                        for (c_idx, car) in v.train_cars.iter_mut().enumerate() {
                            if !car.body.is_instance_valid() {
                                continue;
                            }
                            let car_t = rail_car_t(v.rail_t, c_idx + 1, lut.length_m);
                            let (cpos, cyaw, cpitch) = lut.sample(car_t);
                            car.body.set_position(cpos);
                            car.body.set_rotation(Vector3::new(
                                cpitch,
                                cyaw,
                                roll_sway_rad * (1.0 - 0.15 * (c_idx + 1) as f32),
                            ));
                        }
                    }
                    if is_ridden {
                        let euler_yxz = Vector3::new(
                            v.motion.visual_pitch_rad,
                            v.yaw,
                            v.motion.visual_roll_rad,
                        );
                        let basis = Basis::from_euler(EulerOrder::YXZ, euler_yxz);
                        let fwd = basis * Vector3::new(0.0, 0.0, 1.0);
                        result.rider_pose = Some(RiderMountPose {
                            world_pos: v.pos + basis * Vector3::new(0.0, 2.5, 0.0),
                            euler_yxz,
                            mount_input: FerretMountPoseInput {
                                kind: FerretMountKind::GenericSeated,
                                speed_mps: v.speed,
                                steer: 0.0,
                                ..Default::default()
                            },
                        });
                        result.rider_vel = fwd * v.speed;
                        if world_dt > 0.0 && v.speed.abs() > RAM_MIN_SPEED_MPS {
                            result.ram_hit = Some((v.pos, v.speed.abs()));
                        }
                    }
                }
                VehicleKind::MineCart => {
                    if veh_dt > 0.0 && (is_ridden || v.speed.abs() > 0.05) {
                        let prev_y = v.pos.y;
                        let step_throttle = if is_ridden { throttle } else { 0.0 };
                        v.speed = step_mine_cart_speed(v.speed, step_throttle, is_ridden, veh_dt);
                        let next = v.mine_progress + v.speed * veh_dt;
                        let clamped =
                            next.clamp(MINE_CART_MIN_PROGRESS_M, MINE_CART_MAX_PROGRESS_M);
                        if (clamped - next).abs() > 1e-5 {
                            v.speed = 0.0;
                        }
                        v.mine_progress = clamped;
                        let fwd = Vector3::new(v.mine_yaw.sin(), 0.0, v.mine_yaw.cos());
                        v.pos = v.mine_origin + fwd * v.mine_progress;
                        v.pos.y = map.height(v.pos.x, v.pos.z) + 0.55;
                        let mut probe_pos = v.pos;
                        let mut probe_yaw = v.mine_yaw;
                        if let Some(crash) = probe_and_resolve_wall(
                            wall_query,
                            wall_exclude,
                            wall_last_excl,
                            Some(v.collider_rid),
                            world_host,
                            &mut probe_pos,
                            &mut probe_yaw,
                            &mut v.speed,
                            1.20,
                            0.80,
                            BUMPER_RAY_HEIGHT_ROAD_M,
                            veh_dt,
                        ) && is_ridden
                        {
                            result.wall_crash = Some(crash);
                        }
                        v.motion.vel_y_mps = (v.pos.y - prev_y) / veh_dt;
                        let (pitch, roll) =
                            sample_terrain_pitch_roll(map, v.pos.x, v.pos.z, v.mine_yaw, 1.1, 0.65);
                        if v.node.is_instance_valid() {
                            v.node.set_position(v.pos);
                            v.node.set_rotation(Vector3::new(pitch, v.mine_yaw, roll));
                        }
                        if is_ridden {
                            result.rider_pose = Some(RiderMountPose {
                                world_pos: v.pos + Vector3::new(0.0, 1.35, 0.0),
                                euler_yxz: Vector3::new(0.0, v.mine_yaw, 0.0),
                                mount_input: FerretMountPoseInput {
                                    kind: FerretMountKind::GenericSeated,
                                    speed_mps: v.speed,
                                    steer: 0.0,
                                    ..Default::default()
                                },
                            });
                            result.rider_vel =
                                fwd * v.speed + Vector3::new(0.0, v.motion.vel_y_mps, 0.0);
                        }
                        if v.speed.abs() > RAM_MIN_SPEED_MPS {
                            result.ram_hit = Some((v.pos, v.speed.abs()));
                        }
                    }
                }
                VehicleKind::TrickScooter | VehicleKind::BmxBike => {
                    let is_scooter = matches!(v.kind, VehicleKind::TrickScooter);
                    let trick_kind = if is_scooter {
                        TrickRideKind::TrickScooter
                    } else {
                        TrickRideKind::BmxBike
                    };
                    let half_extents = single_mesh_half_extents_m(v.kind);
                    if veh_dt > 0.0 && (is_ridden || v.motion.is_ghost_coasting()) {
                        let prev_y = v.pos.y;
                        let own_rid = Some(v.collider_rid);
                        let mut pos_arr = [v.pos.x, v.pos.y, v.pos.z];
                        let step_in = if is_ridden {
                            v.motion.ghost_coast_secs = 0.0;
                            trick_input
                        } else {
                            v.motion.ghost_coast_secs =
                                (v.motion.ghost_coast_secs - veh_dt).max(0.0);
                            TrickInput::default()
                        };
                        let Some(trick_state) = v.trick_state.as_mut() else {
                            continue;
                        };
                        let outcome = step_trick_ride(
                            trick_kind,
                            &mut pos_arr,
                            &mut v.yaw,
                            &mut v.speed,
                            &mut v.motion,
                            trick_state,
                            veh_dt,
                            veh_elapsed,
                            step_in,
                            |x, z, yaw| {
                                sample_land_surface(
                                    surface_query,
                                    surface_exclude,
                                    surface_last_excl,
                                    world_host,
                                    map,
                                    prev_y,
                                    own_rid,
                                    x,
                                    z,
                                    yaw,
                                    half_extents[2] * 0.85,
                                    half_extents[0] * 0.85,
                                    false,
                                )
                            },
                        );
                        v.pos = Vector3::new(pos_arr[0], pos_arr[1], pos_arr[2]);
                        if let Some(crash) = probe_and_resolve_wall(
                            wall_query,
                            wall_exclude,
                            wall_last_excl,
                            own_rid,
                            world_host,
                            &mut v.pos,
                            &mut v.yaw,
                            &mut v.speed,
                            half_extents[2],
                            half_extents[0],
                            BUMPER_RAY_HEIGHT_SMALL_M,
                            veh_dt,
                        ) && is_ridden
                        {
                            result.wall_crash = Some(crash);
                        }
                        let pose = outcome.pose;
                        let anim = outcome.anim;
                        let euler_yxz = Vector3::new(
                            pose.visual_pitch_rad,
                            pose.visual_yaw_rad,
                            pose.visual_roll_rad,
                        );
                        let vis_pos = Vector3::new(v.pos.x, pose.visual_y_m, v.pos.z);
                        if v.node.is_instance_valid() {
                            v.node.set_position(vis_pos);
                            v.node.set_rotation(euler_yxz);
                        }
                        if let Some(rig) = v.trick_rig.as_mut() {
                            if rig.bars_fork.is_instance_valid() {
                                rig.bars_fork
                                    .set_rotation(Vector3::new(0.0, anim.steer_bar_yaw_rad, 0.0));
                            }
                            if rig.frame_deck.is_instance_valid() {
                                rig.frame_deck
                                    .set_rotation(Vector3::new(0.0, anim.deck_whip_yaw_rad, 0.0));
                            }
                            if rig.front_wheel.is_instance_valid() {
                                rig.front_wheel
                                    .set_rotation(Vector3::new(anim.wheel_spin_rad, 0.0, 0.0));
                            }
                            if rig.rear_wheel.is_instance_valid() {
                                rig.rear_wheel
                                    .set_rotation(Vector3::new(anim.wheel_spin_rad, 0.0, 0.0));
                            }
                            if let Some(cp) = rig.crank_pedals.as_mut()
                                && cp.is_instance_valid()
                            {
                                cp.set_rotation(Vector3::new(
                                    BMX_CRANK_MESH_ROT_SIGN * anim.crank_spin_rad,
                                    0.0,
                                    0.0,
                                ));
                            }
                        }
                        if is_ridden {
                            let basis = Basis::from_euler(EulerOrder::YXZ, euler_yxz);
                            let origin_arr = if is_scooter {
                                SCOOTER_RIDER_ORIGIN_M
                            } else {
                                BMX_RIDER_ORIGIN_M
                            };
                            let rider_origin_local =
                                Vector3::new(origin_arr[0], origin_arr[1], origin_arr[2]);
                            let fwd = Vector3::new(v.yaw.sin(), 0.0, v.yaw.cos());
                            result.rider_pose = Some(RiderMountPose {
                                world_pos: vis_pos + basis * rider_origin_local,
                                euler_yxz,
                                mount_input: FerretMountPoseInput {
                                    kind: if is_scooter {
                                        FerretMountKind::TrickScooter
                                    } else {
                                        FerretMountKind::BmxBike
                                    },
                                    speed_mps: v.speed,
                                    steer: step_in.steer,
                                    handlebar_yaw_rad: anim.steer_bar_yaw_rad,
                                    crank_spin_rad: anim.crank_spin_rad,
                                    hop_charge: anim.hop_charge,
                                    in_air: anim.in_air,
                                    in_manual: anim.in_manual,
                                    tailwhip_active: anim.tailwhip_active,
                                    barspin_active: anim.barspin_active,
                                    superman_active: anim.superman_active,
                                    tabletop_active: anim.tabletop_active,
                                    no_hander_active: anim.no_hander_active,
                                },
                            });
                            result.rider_vel =
                                fwd * v.speed + Vector3::new(0.0, v.motion.vel_y_mps, 0.0);
                            result.mounted_is_trick_ride = true;
                            result.trick_jumped = outcome.jumped;
                            result.trick_triggered = outcome.trick_triggered;
                            result.stomped_combo = outcome.stomped_combo;
                            result.trick_bail = outcome.bailed;
                            result.trick_in_air = anim.in_air;
                            result.trick_combo_count = anim.combo_count;
                            result.live_trick_hint = if !anim.active_trick_label.is_empty() {
                                Some(anim.active_trick_label)
                            } else {
                                None
                            };
                        }
                        if v.speed.abs() > RAM_MIN_SPEED_MPS {
                            result.ram_hit = Some((v.pos, v.speed.abs()));
                        }
                    }
                }
                VehicleKind::GolfCart
                | VehicleKind::RoadVehicle(_)
                | VehicleKind::Tractor
                | VehicleKind::Scooter => {
                    let Some(t) = land_tuning_for_vehicle(v.kind) else {
                        continue;
                    };
                    let use_road_y = matches!(v.kind, VehicleKind::RoadVehicle(_));
                    if veh_dt > 0.0 && (is_ridden || v.motion.is_ghost_coasting()) {
                        let prev_y = v.pos.y;
                        let own_rid = Some(v.collider_rid);
                        let mut pos_arr = [v.pos.x, v.pos.y, v.pos.z];
                        let sample_fn = |x: f32, z: f32, yaw: f32| {
                            sample_land_surface(
                                surface_query,
                                surface_exclude,
                                surface_last_excl,
                                world_host,
                                map,
                                prev_y,
                                own_rid,
                                x,
                                z,
                                yaw,
                                t.half_len_m,
                                t.half_wid_m,
                                use_road_y,
                            )
                        };
                        let pose = if is_ridden {
                            v.motion.ghost_coast_secs = 0.0;
                            step_land_drive(
                                &mut pos_arr,
                                &mut v.yaw,
                                &mut v.speed,
                                &mut v.motion,
                                veh_dt,
                                veh_elapsed,
                                throttle,
                                steer,
                                handbrake,
                                &t,
                                sample_fn,
                            )
                        } else {
                            step_ghost_coast(
                                &mut pos_arr,
                                &mut v.yaw,
                                &mut v.speed,
                                &mut v.motion,
                                veh_dt,
                                veh_elapsed,
                                &t,
                                sample_fn,
                            )
                        };
                        v.pos = Vector3::new(pos_arr[0], pos_arr[1], pos_arr[2]);
                        if let Some(crash) = probe_and_resolve_wall(
                            wall_query,
                            wall_exclude,
                            wall_last_excl,
                            own_rid,
                            world_host,
                            &mut v.pos,
                            &mut v.yaw,
                            &mut v.speed,
                            t.half_len_m,
                            t.half_wid_m,
                            bumper_ray_height_m(v.kind),
                            veh_dt,
                        ) && is_ridden
                        {
                            result.wall_crash = Some(crash);
                        }
                        if v.node.is_instance_valid() {
                            v.node
                                .set_position(Vector3::new(v.pos.x, v.pos.y + v.motion.suspension_offset_m, v.pos.z));
                            v.node.set_rotation(Vector3::new(
                                pose.visual_pitch_rad,
                                pose.visual_yaw_rad,
                                pose.visual_roll_rad,
                            ));
                        }
                        if is_ridden {
                            let fwd = Vector3::new(v.yaw.sin(), 0.0, v.yaw.cos());
                            let euler_yxz = Vector3::new(
                                pose.visual_pitch_rad,
                                pose.visual_yaw_rad,
                                pose.visual_roll_rad,
                            );
                            let basis = Basis::from_euler(EulerOrder::YXZ, euler_yxz);
                            let vis_pos = Vector3::new(v.pos.x, pose.visual_y_m, v.pos.z);
                            result.rider_pose = Some(RiderMountPose {
                                world_pos: vis_pos + basis * Vector3::new(0.0, t.rider_height_m, 0.0),
                                euler_yxz: Vector3::new(0.0, pose.visual_yaw_rad, 0.0),
                                mount_input: FerretMountPoseInput {
                                    kind: FerretMountKind::GenericSeated,
                                    speed_mps: v.speed,
                                    steer,
                                    ..Default::default()
                                },
                            });
                            result.rider_vel =
                                fwd * v.speed + Vector3::new(0.0, v.motion.vel_y_mps, 0.0);
                        }
                        if v.speed.abs() > RAM_MIN_SPEED_MPS {
                            result.ram_hit = Some((v.pos, v.speed.abs()));
                        }
                    }
                }
                VehicleKind::RiverKayak | VehicleKind::Speedboat => {
                    let Some(t) = water_tuning_for_vehicle(v.kind) else {
                        continue;
                    };
                    if is_ridden {
                        let mut pos_arr = [v.pos.x, v.pos.y, v.pos.z];
                        let include_current = matches!(v.kind, VehicleKind::RiverKayak);
                        let (hl, hw) = if include_current {
                            (1.4, 0.45)
                        } else {
                            (2.2, 0.95)
                        };
                        let pose = step_water_drive(
                            &mut pos_arr,
                            &mut v.yaw,
                            &mut v.speed,
                            &mut v.motion,
                            rider_dt,
                            rider_elapsed_secs,
                            throttle,
                            steer,
                            &t,
                            |x, z, yaw| {
                                sample_water_surface(map, x, z, yaw, hl, hw, include_current)
                            },
                        );
                        v.pos = Vector3::new(pos_arr[0], pos_arr[1], pos_arr[2]);
                        if let Some(crash) = probe_and_resolve_wall(
                            wall_query,
                            wall_exclude,
                            wall_last_excl,
                            Some(v.collider_rid),
                            world_host,
                            &mut v.pos,
                            &mut v.yaw,
                            &mut v.speed,
                            hl,
                            hw,
                            BUMPER_RAY_HEIGHT_SMALL_M,
                            rider_dt,
                        ) {
                            result.wall_crash = Some(crash);
                        }
                        if v.node.is_instance_valid() {
                            v.node
                                .set_position(Vector3::new(v.pos.x, pose.visual_y_m, v.pos.z));
                            v.node.set_rotation(Vector3::new(
                                pose.visual_pitch_rad,
                                pose.visual_yaw_rad,
                                pose.visual_roll_rad,
                            ));
                        }
                        let fwd = Vector3::new(v.yaw.sin(), 0.0, v.yaw.cos());
                        result.rider_pose = Some(RiderMountPose {
                            world_pos: Vector3::new(
                                v.pos.x,
                                pose.visual_y_m + t.rider_height_m,
                                v.pos.z,
                            ),
                            euler_yxz: Vector3::new(0.0, pose.visual_yaw_rad, 0.0),
                            mount_input: FerretMountPoseInput {
                                kind: FerretMountKind::GenericSeated,
                                speed_mps: v.speed,
                                steer,
                                ..Default::default()
                            },
                        });
                        result.rider_vel = fwd * v.speed;
                        if v.speed.abs() > RAM_MIN_SPEED_MPS {
                            result.ram_hit = Some((v.pos, v.speed.abs()));
                        }
                    }
                }
            }
            v.update_visibility_and_shadow_lod(focus_pos, is_ridden);
        }

        // 3. Step autonomous road traffic (reused scratch buffer -> zero per-frame allocs).
        if world_dt > 0.0 {
            self.obstacle_scratch.clear();
            self.obstacle_scratch.extend_from_slice(pedestrian_obstacles);
            if mounted_idx.is_none() {
                self.obstacle_scratch
                    .push([focus_pos.x, focus_pos.y, focus_pos.z]);
            }
            self.traffic_sim.step(world_dt, map, &self.obstacle_scratch);
        }

        // 4a. Step dismounted ghost-coasting road traffic vehicle (if any) on `world_dt`.
        let mut finish_coasting_idx = None;
        if world_dt > 0.0
            && let Some((t_idx, ref mut coast_motion, ref mut coast_pose)) = self.coasting_traffic
        {
            if let Some(tv) = self.traffic_sim.vehicles().get(t_idx).cloned() {
                let t = road_drive_tuning(tv.kind);
                let prev_y = tv.pos[1];
                let own_rid = self
                    .traffic_nodes
                    .get(t_idx)
                    .and_then(|s| s.as_ref().map(|slot| slot.collider_rid));
                let mut pos_arr = tv.pos;
                let mut yaw = tv.yaw_rad;
                let mut speed = tv.speed_mps;
                let pose = step_ghost_coast(
                    &mut pos_arr,
                    &mut yaw,
                    &mut speed,
                    coast_motion,
                    world_dt,
                    world_elapsed_secs,
                    &t,
                    |x, z, y| {
                        sample_land_surface(
                            surface_query,
                            surface_exclude,
                            surface_last_excl,
                            world_host,
                            map,
                            prev_y,
                            own_rid,
                            x,
                            z,
                            y,
                            t.half_len_m,
                            t.half_wid_m,
                            true,
                        )
                    },
                );
                let mut pos_v = Vector3::new(pos_arr[0], pos_arr[1], pos_arr[2]);
                let _ = probe_and_resolve_wall(
                    wall_query,
                    wall_exclude,
                    wall_last_excl,
                    own_rid,
                    world_host,
                    &mut pos_v,
                    &mut yaw,
                    &mut speed,
                    t.half_len_m,
                    t.half_wid_m,
                    BUMPER_RAY_HEIGHT_ROAD_M,
                    world_dt,
                );
                *coast_pose = DriveStepPose {
                    visual_y_m: pos_v.y + coast_motion.suspension_offset_m,
                    ..pose
                };
                self.traffic_sim.sync_hijacked_pose(
                    t_idx,
                    [pos_v.x, pos_v.y, pos_v.z],
                    yaw,
                    pose.visual_pitch_rad,
                    speed,
                );
                if speed.abs() > RAM_MIN_SPEED_MPS && result.ram_hit.is_none() {
                    result.ram_hit = Some((pos_v, speed.abs()));
                }
                if !coast_motion.is_ghost_coasting() {
                    finish_coasting_idx = Some(t_idx);
                }
            } else {
                finish_coasting_idx = Some(t_idx);
            }
        }
        if let Some(done_idx) = finish_coasting_idx {
            self.coasting_traffic = None;
            self.traffic_sim.set_hijacked(done_idx, false);
        }

        // 4b. Drive hijacked road traffic vehicle with full suspension/drift/airtime/wall physics.
        if let Some(t_idx) = self.active_mounted_traffic
            && let Some(tv) = self.traffic_sim.vehicles().get(t_idx).cloned()
        {
            let t = road_drive_tuning(tv.kind);
            let prev_y = tv.pos[1];
            let own_rid = self
                .traffic_nodes
                .get(t_idx)
                .and_then(|s| s.as_ref().map(|slot| slot.collider_rid));
            let mut pos_arr = tv.pos;
            let mut yaw = tv.yaw_rad;
            let mut speed = tv.speed_mps;
            let pose = step_land_drive(
                &mut pos_arr,
                &mut yaw,
                &mut speed,
                &mut self.hijacked_motion,
                rider_dt,
                rider_elapsed_secs,
                throttle,
                steer,
                handbrake,
                &t,
                |x, z, y| {
                    sample_land_surface(
                        surface_query,
                        surface_exclude,
                        surface_last_excl,
                        world_host,
                        map,
                        prev_y,
                        own_rid,
                        x,
                        z,
                        y,
                        t.half_len_m,
                        t.half_wid_m,
                        true,
                    )
                },
            );
            let mut world_pos = Vector3::new(pos_arr[0], pos_arr[1], pos_arr[2]);
            if let Some(crash) = probe_and_resolve_wall(
                wall_query,
                wall_exclude,
                wall_last_excl,
                own_rid,
                world_host,
                &mut world_pos,
                &mut yaw,
                &mut speed,
                t.half_len_m,
                t.half_wid_m,
                BUMPER_RAY_HEIGHT_ROAD_M,
                rider_dt,
            ) {
                result.wall_crash = Some(crash);
            }
            let adjusted_pose = DriveStepPose {
                visual_y_m: world_pos.y + self.hijacked_motion.suspension_offset_m,
                ..pose
            };
            self.hijacked_visual_pose = Some(adjusted_pose);
            self.traffic_sim.sync_hijacked_pose(
                t_idx,
                [world_pos.x, world_pos.y, world_pos.z],
                yaw,
                adjusted_pose.visual_pitch_rad,
                speed,
            );

            let fwd = Vector3::new(yaw.sin(), 0.0, yaw.cos());
            let euler_yxz = Vector3::new(
                adjusted_pose.visual_pitch_rad,
                adjusted_pose.visual_yaw_rad,
                adjusted_pose.visual_roll_rad,
            );
            let basis = Basis::from_euler(EulerOrder::YXZ, euler_yxz);
            let vis_pos = Vector3::new(world_pos.x, adjusted_pose.visual_y_m, world_pos.z);
            result.rider_pose = Some(RiderMountPose {
                world_pos: vis_pos + basis * Vector3::new(0.0, t.rider_height_m, 0.0),
                euler_yxz: Vector3::new(0.0, adjusted_pose.visual_yaw_rad, 0.0),
                mount_input: FerretMountPoseInput {
                    kind: FerretMountKind::GenericSeated,
                    speed_mps: speed,
                    steer,
                    ..Default::default()
                },
            });
            result.rider_vel = fwd * speed + Vector3::new(0.0, self.hijacked_motion.vel_y_mps, 0.0);
            if speed.abs() > RAM_MIN_SPEED_MPS {
                result.ram_hit = Some((world_pos, speed.abs()));
            }
        }

        // 5. Stream road traffic visuals around `focus_pos` and refresh hazard positions.
        self.stream_and_sync_traffic_visuals(focus_pos);

        result
    }

    fn stream_and_sync_traffic_visuals(&mut self, focus_pos: Vector3) {
        self.hazard_positions.clear();
        if !is_finite_vec3(focus_pos) {
            return;
        }
        let stream_in_sq = TRAFFIC_STREAM_IN_M * TRAFFIC_STREAM_IN_M;
        let stream_out_sq = TRAFFIC_STREAM_OUT_M * TRAFFIC_STREAM_OUT_M;
        let root_valid = self.root.is_instance_valid();
        let mut active_visuals = 0usize;
        let mut new_spawns_this_tick = 0usize;
        let mut frees_this_tick = 0usize;

        for (idx, v) in self.traffic_sim.vehicles().iter().enumerate() {
            let dx = v.pos[0] - focus_pos.x;
            let dz = v.pos[2] - focus_pos.z;
            let dist_sq = dx * dx + dz * dz;
            let is_mounted = self.active_mounted_traffic == Some(idx);

            if dist_sq <= stream_out_sq
                && (v.speed_mps.abs() >= TRAFFIC_HAZARD_MIN_SPEED_MPS || is_mounted)
            {
                self.hazard_positions.push(v.pos);
            }

            let kind_idx = v.kind.index();
            let slot = &mut self.traffic_nodes[idx];
            if slot.is_none() && root_valid && (is_mounted || dist_sq <= stream_in_sq) {
                let spawn_pos = Vector3::new(v.pos[0], v.pos[1], v.pos[2]);
                let spawn_rot = Vector3::new(v.pitch_rad, v.yaw_rad, 0.0);
                let mut reused = None;
                while let Some(candidate) = self.traffic_pool[kind_idx].pop() {
                    if candidate.body.is_instance_valid() {
                        reused = Some(candidate);
                        break;
                    }
                }
                if let Some(mut pooled) = reused {
                    pooled.body.set_name(&pooled.active_name);
                    pooled.body.set_collision_layer(VEHICLE_COLLISION_LAYER);
                    pooled.body.set_collision_mask(VEHICLE_COLLISION_MASK);
                    let want_shadow =
                        compute_vehicle_shadow_enabled(pooled.shadow_enabled, is_mounted, dist_sq);
                    if want_shadow != pooled.shadow_enabled && pooled.mesh_instance.is_instance_valid()
                    {
                        pooled.mesh_instance.set_cast_shadows_setting(if want_shadow {
                            ShadowCastingSetting::ON
                        } else {
                            ShadowCastingSetting::OFF
                        });
                        pooled.shadow_enabled = want_shadow;
                    }
                    if is_finite_vec3(spawn_pos) {
                        pooled.body.set_position(spawn_pos);
                    }
                    if is_finite_vec3(spawn_rot) {
                        pooled.body.set_rotation(spawn_rot);
                    }
                    pooled.body.reset_physics_interpolation();
                    pooled.body.set_visible(true);
                    *slot = Some(pooled);
                } else if is_mounted || new_spawns_this_tick < MAX_TRAFFIC_NEW_SPAWNS_PER_TICK {
                    new_spawns_this_tick += 1;
                    let pool_seq = self.next_traffic_pool_seq;
                    self.next_traffic_pool_seq = self.next_traffic_pool_seq.wrapping_add(1);
                    let active_str = format!("Traffic_{}_{:02}", v.kind.slug(), pool_seq);
                    let parked_str = format!("_ParkedTraffic_{}_{:02}", v.kind.slug(), pool_seq);
                    let (mut body, collider_rid) = make_vehicle_body(
                        &active_str,
                        v.kind.collider_half_extents_m(),
                        Some(&self.road_collider_shapes[kind_idx]),
                    );
                    let cast_shadow = compute_vehicle_shadow_enabled(false, is_mounted, dist_sq);
                    let mut mi = MeshInstance3D::new_alloc();
                    mi.set_name("Mesh");
                    mi.set_mesh(&self.road_meshes[kind_idx]);
                    mi.set_cast_shadows_setting(if cast_shadow {
                        ShadowCastingSetting::ON
                    } else {
                        ShadowCastingSetting::OFF
                    });
                    mi.set_visibility_range_end(TRAFFIC_VIS_RANGE_END_M);
                    body.add_child(&mi);
                    if is_finite_vec3(spawn_pos) {
                        body.set_position(spawn_pos);
                    }
                    if is_finite_vec3(spawn_rot) {
                        body.set_rotation(spawn_rot);
                    }
                    self.root.add_child(&body);
                    *slot = Some(TrafficVisualSlot {
                        body,
                        mesh_instance: mi,
                        shadow_enabled: cast_shadow,
                        collider_rid,
                        active_name: StringName::from(&active_str),
                        parked_name: StringName::from(&parked_str),
                    });
                }
            } else if slot.is_some() && !is_mounted && dist_sq > stream_out_sq {
                if self.traffic_pool[kind_idx].len() < MAX_TRAFFIC_POOL_PER_KIND {
                    if let Some(mut old) = slot.take()
                        && old.body.is_instance_valid()
                    {
                        old.body.set_name(&old.parked_name);
                        old.body.set_visible(false);
                        old.body.set_collision_layer(0);
                        old.body.set_collision_mask(0);
                        self.traffic_pool[kind_idx].push(old);
                    }
                } else if frees_this_tick < MAX_TRAFFIC_DESPAWNS_PER_TICK {
                    frees_this_tick += 1;
                    if let Some(mut old) = slot.take()
                        && old.body.is_instance_valid()
                    {
                        old.body.set_visible(false);
                        old.body.queue_free();
                    }
                }
            }

            if let Some(tv_slot) = slot.as_mut() {
                if tv_slot.body.is_instance_valid() {
                    let want_shadow =
                        compute_vehicle_shadow_enabled(tv_slot.shadow_enabled, is_mounted, dist_sq);
                    if want_shadow != tv_slot.shadow_enabled
                        && tv_slot.mesh_instance.is_instance_valid()
                    {
                        tv_slot.mesh_instance.set_cast_shadows_setting(if want_shadow {
                            ShadowCastingSetting::ON
                        } else {
                            ShadowCastingSetting::OFF
                        });
                        tv_slot.shadow_enabled = want_shadow;
                    }
                    let custom_pose = if is_mounted {
                        self.hijacked_visual_pose
                    } else if let Some((c_idx, _, c_pose)) = self.coasting_traffic
                        && c_idx == idx
                    {
                        Some(c_pose)
                    } else {
                        None
                    };
                    let (target_pos, target_rot) = if let Some(pose) = custom_pose {
                        (
                            Vector3::new(v.pos[0], pose.visual_y_m, v.pos[2]),
                            Vector3::new(
                                pose.visual_pitch_rad,
                                pose.visual_yaw_rad,
                                pose.visual_roll_rad,
                            ),
                        )
                    } else {
                        (
                            Vector3::new(v.pos[0], v.pos[1], v.pos[2]),
                            Vector3::new(v.pitch_rad, v.yaw_rad, 0.0),
                        )
                    };
                    if is_finite_vec3(target_pos) {
                        tv_slot.body.set_position(target_pos);
                    }
                    if is_finite_vec3(target_rot) {
                        tv_slot.body.set_rotation(target_rot);
                    }
                    active_visuals += 1;
                } else {
                    *slot = None;
                }
            }
        }

        // Also expose moving hero/showcase vehicles as pedestrian hazards within range.
        for v in &self.vehicles {
            if v.speed.abs() < TRAFFIC_HAZARD_MIN_SPEED_MPS {
                continue;
            }
            let dx = v.pos.x - focus_pos.x;
            let dz = v.pos.z - focus_pos.z;
            if dx * dx + dz * dz <= stream_out_sq {
                self.hazard_positions.push([v.pos.x, v.pos.y, v.pos.z]);
            }
        }

        self.active_traffic_visuals = active_visuals;
    }

    /// Find the nearest mountable hero, showcase, landmark, or autonomous traffic vehicle.
    pub fn find_nearest(&self, pos: Vector3, max_dist: f32) -> Option<(usize, &'static str, f32)> {
        if !is_finite_vec3(pos) || !max_dist.is_finite() || max_dist < 0.0 {
            return None;
        }
        let max_dist_sq = max_dist * max_dist;
        let mut best: Option<(usize, &'static str, f32)> = None;
        for (i, v) in self.vehicles.iter().enumerate() {
            let d_sq = (v.pos - pos).length_squared();
            if d_sq <= max_dist_sq && best.is_none_or(|b| d_sq < b.2) {
                best = Some((i, v.label, d_sq));
            }
        }
        let hero_count = self.vehicles.len();
        for (i, v) in self.traffic_sim.vehicles().iter().enumerate() {
            let vpos = Vector3::new(v.pos[0], v.pos[1], v.pos[2]);
            let d_sq = (vpos - pos).length_squared();
            if d_sq <= max_dist_sq && best.is_none_or(|b| d_sq < b.2) {
                best = Some((hero_count + i, v.kind.display_name(), d_sq));
            }
        }
        best.map(|(idx, label, d_sq)| (idx, label, d_sq.sqrt()))
    }

    /// Free all Godot vehicle nodes cleanly so zero orphan nodes remain on exit or teardown.
    pub fn shutdown(&mut self) {
        for slot in &mut self.traffic_nodes {
            if let Some(mut old) = slot.take()
                && old.body.is_instance_valid()
            {
                old.body.queue_free();
            }
        }
        for bucket in &mut self.traffic_pool {
            for mut old in bucket.drain(..) {
                if old.body.is_instance_valid() {
                    old.body.queue_free();
                }
            }
        }
        for slot in &mut self.rail_festive_banners {
            for mut banner_root in slot.drain(..) {
                if banner_root.is_instance_valid() {
                    banner_root.queue_free();
                }
            }
        }
        for v in &mut self.vehicles {
            for mut car in v.train_cars.drain(..) {
                if car.body.is_instance_valid() {
                    car.body.queue_free();
                }
            }
            if v.node.is_instance_valid() {
                v.node.queue_free();
            }
        }
        self.vehicles.clear();
        self.active_traffic_visuals = 0;
        self.active_mounted_traffic = None;
        self.prev_mounted_idx = None;
        self.hijacked_visual_pose = None;
        self.coasting_traffic = None;
        self.obstacle_scratch.clear();
        self.hazard_positions.clear();
        if self.root.is_instance_valid() {
            self.root.queue_free();
        }
    }
}

impl Drop for VehicleWorld {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[allow(clippy::too_many_arguments)]
fn sample_land_surface(
    ray_query: &mut Gd<PhysicsRayQueryParameters3D>,
    exclude_arr: &mut Array<Rid>,
    last_excluded_rid: &mut Option<Rid>,
    world_host: &Gd<Node3D>,
    map: &IslandMap,
    prev_y: f32,
    own_rid: Option<Rid>,
    x: f32,
    z: f32,
    yaw: f32,
    half_len_m: f32,
    half_wid_m: f32,
    use_road_y: bool,
) -> LandSurfaceSample {
    let map_y_m = map.height(x, z);
    let base_y_m = if use_road_y {
        road_surface_y(map, x, z)
    } else {
        map_y_m
    };
    let mut surface_y_m = base_y_m;
    let mut pitch_roll_override: Option<(f32, f32)> = None;

    if let Some(mut space) = world_host
        .get_world_3d()
        .and_then(|w| w.get_direct_space_state())
    {
        sync_ray_exclude(ray_query, exclude_arr, last_excluded_rid, own_rid);
        let ray_top = prev_y + SURFACE_RAY_TOP_OFFSET_M;
        let ray_bot = prev_y.min(map_y_m).min(base_y_m) - SURFACE_RAY_BOTTOM_OFFSET_M;
        ray_query.set_from(Vector3::new(x, ray_top, z));
        ray_query.set_to(Vector3::new(x, ray_bot, z));
        let hit = space.intersect_ray(&*ray_query);
        let is_walkable_body = !hit.is_empty()
            && hit
                .get("collider")
                .and_then(|c| {
                    c.try_to::<Gd<StaticBody3D>>()
                        .ok()
                        .map(|_| ())
                        .or_else(|| c.try_to::<Gd<AnimatableBody3D>>().ok().map(|_| ()))
                })
                .is_some();
        if is_walkable_body
            && let Some(hit_pos) = hit.get("position").and_then(|v| v.try_to::<Vector3>().ok())
            && let Some(normal) = hit.get("normal").and_then(|v| v.try_to::<Vector3>().ok())
            && hit_pos.is_finite()
            && normal.is_finite()
            && normal.y >= SURFACE_MIN_NORMAL_Y
        {
            let (resolved_y, use_hit_tilt) =
                resolve_land_surface_hit_y(prev_y, hit_pos.y, base_y_m);
            surface_y_m = resolved_y;
            if use_hit_tilt || normal.y < SURFACE_SLOPE_NORMAL_MAX_Y {
                let (sy, cy) = yaw.sin_cos();
                let n_fwd = normal.x * sy + normal.z * cy;
                let n_left = normal.x * cy - normal.z * sy;
                // Positive X pitch tilts +Z nose down (so backward-leaning normal gives negative pitch = nose UP).
                let pitch = n_fwd
                    .atan2(normal.y)
                    .clamp(-MAX_STATIC_SURFACE_TILT_RAD, MAX_STATIC_SURFACE_TILT_RAD);
                // Positive Z roll tilts +X left side up (so right-leaning normal gives positive roll).
                let roll = (-n_left)
                    .atan2(normal.y)
                    .clamp(-MAX_STATIC_SURFACE_TILT_RAD, MAX_STATIC_SURFACE_TILT_RAD);
                pitch_roll_override = Some((pitch, roll));
            }
        }
    }

    let (pitch_rad, roll_rad) = pitch_roll_override
        .unwrap_or_else(|| sample_terrain_pitch_roll(map, x, z, yaw, half_len_m, half_wid_m));
    let water_y_m = resolve_land_water_y(map, x, z);
    LandSurfaceSample {
        surface_y_m,
        pitch_rad,
        roll_rad,
        water_y_m,
    }
}

/// Canonical land-vehicle water surface lookup routing ocean, rivers, plunge pools, and all ponds
/// through [`IslandMap::water_surface_at`].
fn resolve_land_water_y(map: &IslandMap, x: f32, z: f32) -> Option<f32> {
    let ws = map.water_surface_at(x, z);
    (ws.body_kind != WaterBodyKind::None).then_some(ws.surface_y_m)
}

fn sample_water_surface(
    map: &IslandMap,
    x: f32,
    z: f32,
    yaw: f32,
    half_len_m: f32,
    half_wid_m: f32,
    include_river_current: bool,
) -> WaterSurfaceSample {
    let ws = map.water_surface_at(x, z);
    let ground_y_m = ws.seabed_y_m;
    let water_y_m = if ws.body_kind != WaterBodyKind::None {
        ws.surface_y_m
    } else {
        // Outside any water body: push virtual water below dry ground so watercraft beaches cleanly.
        SEA_LEVEL.min(ground_y_m - 1.0)
    };
    let river_current_dir_xz = if include_river_current && ws.body_kind == WaterBodyKind::River {
        let fx = ws.flow_vel_xz_mps[0];
        let fz = ws.flow_vel_xz_mps[1];
        let flen = fx.hypot(fz);
        if flen > 1e-4 {
            Some([fx / flen, fz / flen])
        } else {
            None
        }
    } else {
        None
    };
    let (ground_pitch_rad, ground_roll_rad) =
        sample_terrain_pitch_roll(map, x, z, yaw, half_len_m, half_wid_m);
    WaterSurfaceSample {
        ground_y_m,
        water_y_m,
        river_current_dir_xz,
        ground_pitch_rad,
        ground_roll_rad,
    }
}

/// Probe center, left, and right bumper rays at `y + bumper_height_m` against static walls
/// and other solid `AnimatableBody3D` vehicles (`normal.y.abs() < 0.55`).
/// Reuses `ray_query` and `exclude_arr` with zero per-frame allocations.
#[allow(clippy::too_many_arguments)]
fn probe_and_resolve_wall(
    ray_query: &mut Gd<PhysicsRayQueryParameters3D>,
    exclude_arr: &mut Array<Rid>,
    last_excluded_rid: &mut Option<Rid>,
    own_rid: Option<Rid>,
    world_host: &Gd<Node3D>,
    pos: &mut Vector3,
    yaw: &mut f32,
    speed: &mut f32,
    half_len_m: f32,
    half_wid_m: f32,
    bumper_height_m: f32,
    dt: f32,
) -> Option<(Vector3, f32)> {
    if speed.abs() < 0.4 {
        return None;
    }
    let mut space = world_host
        .get_world_3d()
        .and_then(|w| w.get_direct_space_state())?;

    sync_ray_exclude(ray_query, exclude_arr, last_excluded_rid, own_rid);
    let sign = if *speed < 0.0 { -1.0 } else { 1.0 };
    let fwd = Vector3::new(yaw.sin() * sign, 0.0, yaw.cos() * sign);
    let right = Vector3::new(yaw.cos(), 0.0, -yaw.sin());
    let probe_dist_m = half_len_m + (speed.abs() * dt).max(0.35) + 0.15;
    let base_origin = Vector3::new(pos.x, pos.y + bumper_height_m, pos.z);
    let lateral_offsets = [0.0, -half_wid_m * 0.78, half_wid_m * 0.78];

    let mut closest: Option<(f32, Vector3, Vector3)> = None;
    for lat in lateral_offsets {
        let from = base_origin + right * lat;
        let to = from + fwd * probe_dist_m;
        ray_query.set_from(from);
        ray_query.set_to(to);
        let hit = space.intersect_ray(&*ray_query);
        if hit.is_empty() {
            continue;
        }
        // Bounce off static world geometry AND other solid AnimatableBody3D vehicles.
        let is_solid = hit
            .get("collider")
            .and_then(|c| {
                c.try_to::<Gd<StaticBody3D>>()
                    .ok()
                    .map(|_| ())
                    .or_else(|| c.try_to::<Gd<AnimatableBody3D>>().ok().map(|_| ()))
            })
            .is_some();
        if !is_solid {
            continue;
        }
        let Some(normal) = hit.get("normal").and_then(|v| v.try_to::<Vector3>().ok()) else {
            continue;
        };
        if normal.y.abs() >= WALL_VERTICAL_NORMAL_MAX_Y {
            continue;
        }
        let Some(hit_pos) = hit.get("position").and_then(|v| v.try_to::<Vector3>().ok()) else {
            continue;
        };
        let dist = (hit_pos - from).length();
        if closest.is_none_or(|c| dist < c.0) {
            closest = Some((dist, hit_pos, normal));
        }
    }

    let (hit_dist_m, hit_pos, normal) = closest?;
    let bounce = resolve_wall_bounce(
        [pos.x, pos.y, pos.z],
        *yaw,
        *speed,
        [normal.x, normal.z],
        hit_dist_m,
        probe_dist_m,
    );
    *pos = Vector3::new(bounce.new_pos[0], bounce.new_pos[1], bounce.new_pos[2]);
    *yaw = bounce.new_yaw_rad;
    *speed = bounce.new_speed_mps;
    bounce.crash_speed_mps.map(|impact| (hit_pos, impact))
}

/// Wrap a trailing rail car's normalized loop parameter behind `loco_t` cleanly into `[0, 1)`.
#[inline]
pub fn rail_car_t(loco_t: f32, car_idx: usize, loop_len_m: f32) -> f32 {
    if !loco_t.is_finite() || !loop_len_m.is_finite() || loop_len_m <= 1.0 {
        return 0.0;
    }
    let offset_t = (car_idx as f32 * TRAIN_CAR_SPACING_M) / loop_len_m;
    (loco_t - offset_t).rem_euclid(1.0)
}

/// Pure-Rust MineCart longitudinal speed step with no unconditional forward drift and smooth coast decay.
#[inline]
pub fn step_mine_cart_speed(cur_speed: f32, throttle: f32, is_ridden: bool, dt: f32) -> f32 {
    let safe_speed = if cur_speed.is_finite() { cur_speed } else { 0.0 };
    let safe_dt = if dt.is_finite() && dt > 0.0 {
        dt.clamp(0.0, MAX_DT_SECS)
    } else {
        return safe_speed;
    };
    let safe_throttle = if is_ridden && throttle.is_finite() {
        throttle.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let next = if safe_throttle.abs() >= 0.05 {
        safe_speed + safe_throttle * 26.0 * safe_dt
    } else {
        let decayed = safe_speed * (-3.2 * safe_dt).exp();
        if decayed.abs() < 0.05 { 0.0 } else { decayed }
    };
    next.clamp(-10.0, 28.0)
}

/// Pure-Rust dual-dt resolver isolating the ridden vehicle step from `world_dt` (freeze/slow-mo).
#[inline]
pub fn resolve_vehicle_step_dt(is_ridden: bool, rider_dt: f32, world_dt: f32) -> f32 {
    let raw = if is_ridden { rider_dt } else { world_dt };
    if raw.is_finite() && raw > 0.0 {
        sanitize_vehicle_dt(raw)
    } else {
        0.0
    }
}

fn rail_surface_y(map: &IslandMap, x: f32, z: f32) -> f32 {
    map.height(x, z).max(SEA_LEVEL + TRAIN_MIN_Y_ABOVE_SEA_M) + TRAIN_DECK_Y_OFFSET_M
}

fn sample_train_pose(map: &IslandMap, loop_id: RailLoopId, rail_t: f32) -> (Vector3, f32, f32) {
    let len = map.rail_loop_length(loop_id).max(100.0);
    let dt_t = (TRAIN_LOOKAHEAD_M / len).clamp(0.0005, 0.02);
    let (p, _) = map.sample_rail_loop(loop_id, rail_t);
    let (p_back, _) = map.sample_rail_loop(loop_id, (rail_t - dt_t).rem_euclid(1.0));
    let (p_fwd, _) = map.sample_rail_loop(loop_id, (rail_t + dt_t).rem_euclid(1.0));

    let y = rail_surface_y(map, p[0], p[1]);
    let y_back = rail_surface_y(map, p_back[0], p_back[1]);
    let y_fwd = rail_surface_y(map, p_fwd[0], p_fwd[1]);

    let dx = p_fwd[0] - p_back[0];
    let dz = p_fwd[1] - p_back[1];
    let horiz = dx.hypot(dz).max(0.01);
    let yaw = dx.atan2(dz);
    let pitch = -((y_fwd - y_back).atan2(horiz)).clamp(-0.35, 0.35);

    (Vector3::new(p[0], y, p[1]), yaw, pitch)
}

fn nearest_point_and_tangent(pts: &[[f32; 2]], x: f32, z: f32) -> ([f32; 2], [f32; 2]) {
    let mut best_pt = pts.first().copied().unwrap_or([x, z]);
    let mut best_dir = [0.0, 1.0];
    let mut best_d_sq = f32::MAX;
    for w in pts.windows(2) {
        let a = w[0];
        let b = w[1];
        let abx = b[0] - a[0];
        let abz = b[1] - a[1];
        let len_sq = (abx * abx + abz * abz).max(0.0001);
        let t = (((x - a[0]) * abx + (z - a[1]) * abz) / len_sq).clamp(0.0, 1.0);
        let px = a[0] + abx * t;
        let pz = a[1] + abz * t;
        let d_sq = (x - px) * (x - px) + (z - pz) * (z - pz);
        if d_sq < best_d_sq {
            best_d_sq = d_sq;
            best_pt = [px, pz];
            let len = len_sq.sqrt();
            best_dir = [abx / len, abz / len];
        }
    }
    (best_pt, best_dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_vehicle_dt_guards_non_finite_and_out_of_range_steps() {
        assert_eq!(sanitize_vehicle_dt(f32::NAN), MIN_DT_SECS);
        assert_eq!(sanitize_vehicle_dt(f32::INFINITY), MIN_DT_SECS);
        assert_eq!(sanitize_vehicle_dt(f32::NEG_INFINITY), MIN_DT_SECS);
        assert_eq!(sanitize_vehicle_dt(-1.0), MIN_DT_SECS);
        assert_eq!(sanitize_vehicle_dt(0.0), MIN_DT_SECS);
        assert_eq!(sanitize_vehicle_dt(1.0), MAX_DT_SECS);
        assert!((sanitize_vehicle_dt(1.0 / 60.0) - (1.0 / 60.0)).abs() < 1e-6);
    }

    #[test]
    fn road_vehicle_catalog_has_unique_slugs_dense_indices_and_positive_dimensions() {
        let mut slugs = std::collections::HashSet::new();
        for (i, kind) in RoadVehicleKind::ALL.into_iter().enumerate() {
            assert_eq!(kind.index(), i);
            assert!(
                slugs.insert(kind.slug()),
                "duplicate RoadVehicleKind slug: {}",
                kind.slug()
            );
            let [w, h, l] = kind.target_dimensions_m();
            assert!(w > 1.0 && h > 1.0 && l > 2.0, "invalid dimensions for {kind:?}");
        }
        assert_eq!(slugs.len(), 12);
    }

    #[test]
    fn showcase_lot_slots_are_flat_and_clear() {
        let map = IslandMap::new();
        let mut min_y = f32::MAX;
        let mut max_y = f32::MIN;
        for row in 0..2 {
            for col in 0..6 {
                let [wx, wz] = showcase_slot_xz(row, col);
                let y = map.height(wx, wz);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
                let (pitch, roll) =
                    sample_terrain_pitch_roll(&map, wx, wz, SHOWCASE_VEHICLE_YAW_RAD, 2.0, 1.0);
                assert!(
                    pitch.abs() < 0.08 && roll.abs() < 0.08,
                    "slot ({row},{col}) too steep"
                );
            }
        }
        assert!(
            max_y - min_y < 0.35,
            "showcase meadow span too uneven: {}",
            max_y - min_y
        );
    }

    #[test]
    fn harbor_speedboat_and_upper_kayak_spawn_in_water() {
        let map = IslandMap::new();
        let (sb_pos, _) = harbor_speedboat_spawn(&map);
        assert!(
            map.land_mask(sb_pos.x, sb_pos.z) < SPEEDBOAT_BAY_OPEN_MASK,
            "Harbor Speedboat not in open bay water at ({:.1}, {:.1}) mask={:.3}",
            sb_pos.x,
            sb_pos.z,
            map.land_mask(sb_pos.x, sb_pos.z)
        );
        assert!((sb_pos.y - (SEA_LEVEL + SPEEDBOAT_WATERLINE_OFFSET_M)).abs() < 1e-4);

        let (uk_pos, _) =
            river_kayak_spawn(&map, UPPER_KAYAK_SEARCH_XZ[0], UPPER_KAYAK_SEARCH_XZ[1]);
        let (rd, rw, is_main) = map.river_dist(uk_pos.x, uk_pos.z);
        assert!(
            is_main && rd < rw * 0.5,
            "Upper River Kayak not in river_main: rd={rd:.2} rw={rw:.2} is_main={is_main}"
        );
        let bed_y = map.height(uk_pos.x, uk_pos.z);
        assert!(
            uk_pos.y > bed_y,
            "Upper River Kayak ({:.2}) must float above bed ({bed_y:.2})",
            uk_pos.y
        );
    }

    #[test]
    fn rail_schedule_state_ids_match_contract() {
        assert_eq!(RailScheduleState::default(), RailScheduleState::OnTime);
        assert_eq!(RailScheduleState::OnTime.id(), "on_time");
        assert_eq!(RailScheduleState::DerailedFestive.id(), "derailed_festive");
        assert_eq!(rail_loop_index(RailLoopId::MainLoop), 0);
        assert_eq!(rail_loop_index(RailLoopId::MegalopolisLoop), 1);
    }

    #[test]
    fn rail_schedule_on_time_is_steady_with_zero_sway() {
        for &t in &[0.0_f32, 0.5, 1.7, 12.3, 120.0] {
            let (speed_mps, roll_sway_rad) = compute_rail_train_motion(RailScheduleState::OnTime, t);
            assert!((speed_mps - 22.0).abs() < 1e-6);
            assert_eq!(roll_sway_rad, 0.0);
        }
    }

    #[test]
    fn rail_schedule_derailed_festive_has_bounded_variable_speed_and_sway() {
        let mut min_speed = f32::MAX;
        let mut max_speed = f32::MIN;
        let mut max_abs_sway = 0.0_f32;
        for step in 0..400 {
            let t = step as f32 * 0.05;
            let (speed_mps, roll_sway_rad) =
                compute_rail_train_motion(RailScheduleState::DerailedFestive, t);
            assert!(
                (12.0..=30.0).contains(&speed_mps),
                "speed {speed_mps} out of [12.0, 30.0] at t={t}"
            );
            assert!(
                roll_sway_rad.abs() <= RAIL_DERAILED_ROLL_SWAY_RAD + 1e-6,
                "sway {roll_sway_rad} out of bounds at t={t}"
            );
            min_speed = min_speed.min(speed_mps);
            max_speed = max_speed.max(speed_mps);
            max_abs_sway = max_abs_sway.max(roll_sway_rad.abs());
        }
        assert!(max_speed - min_speed > 12.0, "expected playful speed variation");
        assert!(max_abs_sway > 0.08, "expected non-zero festive roll sway");
    }

    #[test]
    fn rail_schedule_motion_guards_non_finite_elapsed_secs() {
        for &bad_t in &[f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            for state in [RailScheduleState::OnTime, RailScheduleState::DerailedFestive] {
                let (speed_mps, roll_sway_rad) = compute_rail_train_motion(state, bad_t);
                assert!(speed_mps.is_finite() && (speed_mps - 22.0).abs() < 1e-6);
                assert!(roll_sway_rad.is_finite() && roll_sway_rad == 0.0);
            }
        }
    }

    #[test]
    fn vehicle_water_queries_match_canonical_water_surface_at_across_ocean_rivers_ponds_and_land() {
        let map = IslandMap::new();

        // 1. All 3 freshwater ponds are recognized for both land vehicles and watercraft.
        for p in &map.ponds {
            let expected = map.water_surface_at(p.x, p.z);
            assert_eq!(expected.body_kind, WaterBodyKind::Pond, "pond {}", p.slug);
            let land_wy = resolve_land_water_y(&map, p.x, p.z);
            assert_eq!(land_wy, Some(expected.surface_y_m), "land pond {}", p.slug);
            let wc = sample_water_surface(&map, p.x, p.z, 0.0, 1.4, 0.45, true);
            assert!(
                (wc.water_y_m - expected.surface_y_m).abs() < 1e-4,
                "watercraft pond {} water_y mismatch: {} vs {}",
                p.slug,
                wc.water_y_m,
                expected.surface_y_m
            );
            assert!(
                wc.river_current_dir_xz.is_none(),
                "still pond {} should have no river current",
                p.slug
            );
        }

        // 2. River main yields exact canonical water height and unit downstream current.
        let (uk_pos, _) =
            river_kayak_spawn(&map, UPPER_KAYAK_SEARCH_XZ[0], UPPER_KAYAK_SEARCH_XZ[1]);
        let r_exp = map.water_surface_at(uk_pos.x, uk_pos.z);
        assert_eq!(r_exp.body_kind, WaterBodyKind::River);
        assert_eq!(resolve_land_water_y(&map, uk_pos.x, uk_pos.z), Some(r_exp.surface_y_m));
        let wc_r = sample_water_surface(&map, uk_pos.x, uk_pos.z, 0.0, 1.4, 0.45, true);
        assert!((wc_r.water_y_m - r_exp.surface_y_m).abs() < 1e-4);
        let dir = wc_r
            .river_current_dir_xz
            .expect("kayak in river_main should receive unit downstream current");
        assert!((dir[0].hypot(dir[1]) - 1.0).abs() < 1e-4);

        // 3. Open bay ocean yields SEA_LEVEL with no river current.
        let (sb_pos, _) = harbor_speedboat_spawn(&map);
        let o_exp = map.water_surface_at(sb_pos.x, sb_pos.z);
        assert_eq!(o_exp.body_kind, WaterBodyKind::Ocean);
        assert_eq!(resolve_land_water_y(&map, sb_pos.x, sb_pos.z), Some(SEA_LEVEL));
        let wc_o = sample_water_surface(&map, sb_pos.x, sb_pos.z, 0.0, 2.2, 0.95, true);
        assert!((wc_o.water_y_m - SEA_LEVEL).abs() < 1e-4);
        assert!(wc_o.river_current_dir_xz.is_none());

        // 4. Dry inland landmark ground returns None for land wading and beaches watercraft below ground.
        let orchard = LandmarkId::AppleOrchardMarket.spec();
        assert_eq!(resolve_land_water_y(&map, orchard.x, orchard.z), None);
        let wc_dry = sample_water_surface(&map, orchard.x, orchard.z, 0.0, 1.4, 0.45, true);
        assert!(wc_dry.water_y_m < wc_dry.ground_y_m);
        assert!(wc_dry.river_current_dir_xz.is_none());
    }

    #[test]
    fn vehicle_shadow_visibility_hysteresis_and_cave_underpass_floor_resolution() {
        // Unified shadow hysteresis (44 m enable / 50 m disable; always ON while mounted).
        assert!(compute_vehicle_shadow_enabled(false, false, 42.0 * 42.0));
        assert!(!compute_vehicle_shadow_enabled(true, false, 52.0 * 52.0));
        assert!(compute_vehicle_shadow_enabled(true, false, 47.0 * 47.0));
        assert!(!compute_vehicle_shadow_enabled(false, false, 47.0 * 47.0));
        assert!(compute_vehicle_shadow_enabled(false, true, 200.0 * 200.0));

        // Visibility hysteresis for parked road/showcase vehicles (225/235 m) and trains (425/445 m).
        assert!(compute_vehicle_visible(false, false, false, 220.0 * 220.0));
        assert!(!compute_vehicle_visible(true, false, false, 240.0 * 240.0));
        assert!(compute_vehicle_visible(true, false, false, 230.0 * 230.0));
        assert!(!compute_vehicle_visible(false, false, false, 230.0 * 230.0));
        assert!(compute_vehicle_visible(false, true, false, 900.0 * 900.0));
        assert!(compute_vehicle_visible(false, false, true, 400.0 * 400.0));
        assert!(!compute_vehicle_visible(true, false, true, 460.0 * 460.0));

        // Exterior bridge above terrain adopts hit_y and tilts to deck.
        assert_eq!(resolve_land_surface_hit_y(10.0, 12.0, 8.0), (12.0, true));
        // Cave floor underneath high mountain roof stays on cave floor instead of snapping to roof!
        assert_eq!(resolve_land_surface_hit_y(5.0, 5.1, 28.0), (5.1, true));
        // Surface-level ground hit below base_y clamps safely to base_y.
        assert_eq!(resolve_land_surface_hit_y(8.0, 7.9, 8.0), (8.0, false));
    }

    #[test]
    fn dual_dt_rail_car_wrap_and_mine_cart_coast_behave_cleanly() {
        // Dual-dt keeps unmounted traffic frozen during Time Stop while rider advances.
        assert_eq!(resolve_vehicle_step_dt(false, 1.0 / 60.0, 0.0), 0.0);
        assert!((resolve_vehicle_step_dt(true, 1.0 / 60.0, 0.0) - (1.0 / 60.0)).abs() < 1e-6);
        assert!((resolve_vehicle_step_dt(false, 1.0 / 60.0, 0.004) - 0.004).abs() < 1e-6);

        // Trailing rail cars wrap cleanly behind t=0.0 across the loop seam.
        let c1 = rail_car_t(0.002, 1, 1000.0);
        assert!(c1 > 0.99 && c1 < 1.0, "expected wrapped c1 near 0.992, got {c1}");
        assert_eq!(rail_car_t(f32::NAN, 1, 1000.0), 0.0);

        // MineCart stays still at zero throttle and coasts down smoothly when dismounted.
        assert_eq!(step_mine_cart_speed(0.0, 0.0, true, 1.0 / 60.0), 0.0);
        let pushed = step_mine_cart_speed(0.0, 1.0, true, 1.0 / 60.0);
        assert!(pushed > 0.3);
        let coasted = step_mine_cart_speed(10.0, 0.0, false, 0.05);
        assert!(coasted < 10.0 && coasted > 0.0);
    }
}
