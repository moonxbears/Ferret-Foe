//! Shared architectural primitives, spawn descriptors, interior lighting, distinct named node
//! builders, and district dispatcher for all 33 hero landmarks.

pub mod frontier;
pub mod megalopolis;
pub mod rural;
pub mod rurban;
pub mod suburban;
pub mod urban;
pub mod vents;

pub use vents::{
    AirVentDuctSpec, VENT_MIN_INNER_CLEARANCE_M, VENT_WALL_THICK_M, VentFanSpec, VentGrateSpec,
    VentSegmentSpec, add_air_vent_duct, validate_vent_duct_spec,
};

use crate::world::catalog::companions::APPLE_TREE_RECIPE;
use crate::world::catalog::defs::TREE_PLANTER_TRUNK_SEAT_Y_M;
use crate::world::catalog::{CatalogAssetId, CatalogLibrary, CompanionOffset};
use crate::world::dressing::spatial::is_natural_tree_ground;
use crate::world::landmarks::LandmarkId;
use crate::world::map::{District, IslandMap};
use crate::world::materials::{MaterialKey, MaterialPalette};
use crate::world::mesh_cache::MeshCache;

pub use crate::world::interiors::builder::attach_landmark_room_interior;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::light_3d::Param as LightParam;
use godot::classes::reflection_probe::{AmbientMode, UpdateMode as ProbeUpdateMode};
use godot::classes::{
    ArrayMesh, BoxMesh, BoxShape3D, CollisionShape3D, CylinderMesh, CylinderShape3D, Material,
    Mesh, MeshInstance3D, Node3D, OmniLight3D, ReflectionProbe, Shape3D, StaticBody3D,
};
use godot::prelude::*;

/// Virtual material slots for shader-driven translucent water/waterfall panels inside landmarks.
pub const SHADER_WATER_WATERFALL_SLOT: usize = MaterialKey::COUNT;
pub const SHADER_WATER_POOL_SLOT: usize = MaterialKey::COUNT + 1;

/// Visibility cull distance for small trim, moldings, mullions, fences, rails, and museum details.
pub const VIS_RANGE_DETAIL_M: f32 = 72.0;
/// Visibility cull distance for interior-only floors, platforms, stairs, and furnishings.
pub const VIS_RANGE_INTERIOR_M: f32 = 130.0;
/// Visibility cull distance for non-skyline structural decks, walls, plazas, piers, ramps, and cliffs.
pub const VIS_RANGE_BUILDING_M: f32 = 285.0;

const INTERIOR_FILL_COLOR_RGB: (f32, f32, f32) = (1.0, 0.82, 0.50);
const INTERIOR_PROBE_AMBIENT_ENERGY: f32 = 0.48;
const INTERIOR_PROBE_INTENSITY: f32 = 0.95;
const DOOR_TRIM_JAMB_W_M: f32 = 0.20;
const DOOR_TRIM_LINTEL_H_M: f32 = 0.22;
const DOOR_TRIM_CAP_H_M: f32 = 0.09;
const THRESHOLD_STEP_UPPER_H_M: f32 = 0.24;
const THRESHOLD_STEP_UPPER_D_M: f32 = 0.50;
const THRESHOLD_STEP_LOWER_H_M: f32 = 0.12;
const THRESHOLD_STEP_LOWER_D_M: f32 = 0.48;
const CORNICE_HEIGHT_M: f32 = 0.22;
const CORNICE_DEPTH_M: f32 = 0.34;
const CORNICE_LIP_HEIGHT_M: f32 = 0.10;
const FENCE_PANEL_LEN_M: f32 = 4.0;
const FENCE_MIN_TAIL_M: f32 = 0.05;
const TRAMPOLINE_BASE_RADIUS_M: f32 = 2.4;
const GEYSER_BASE_RADIUS_M: f32 = 1.8;
const PEDESTAL_BASE_HEIGHT_M: f32 = 1.2;
const RAMP_THICKNESS_M: f32 = 0.30;
const VENT_WIDTH_M: f32 = 1.1;
const VENT_HEIGHT_M: f32 = 1.05;

/// Build static landmark architecture, separated catalogue objects, and baked `ChaosProps` as
/// distinct named Godot nodes at local origin `(0, 0, 0)` and zero rotation.
pub fn build_landmark_static_scene(
    id: LandmarkId,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
    catalog: &CatalogLibrary,
) -> Result<Gd<Node3D>, String> {
    let mut root = match id.spec().district {
        District::Frontier | District::Ocean => {
            frontier::build_frontier_static(id, mats, mesh_cache, catalog)
        }
        District::Rural => rural::build_rural_static(id, mats, mesh_cache, catalog),
        District::Rurban => rurban::build_rurban_static(id, mats, mesh_cache, catalog),
        District::Suburban | District::PeriUrban => {
            suburban::build_suburban_static(id, mats, mesh_cache, catalog)
        }
        District::Urban => urban::build_urban_static(id, mats, mesh_cache, catalog),
        District::Megalopolis => {
            megalopolis::build_megalopolis_static(id, mats, mesh_cache, catalog)
        }
    }?;

    let spawns = collect_landmark_spawns(id, Vector3::ZERO, 0.0);
    if let Err(err) = apply_landmark_tree_planters(id, &mut root, catalog) {
        root.free();
        return Err(err);
    }
    let mut chaos_props = Node3D::new_alloc();
    chaos_props.set_name("ChaosProps");
    root.add_child(&chaos_props);
    for (i, sp) in spawns.props.iter().enumerate() {
        let prop = match catalog.instantiate_prop(
            sp.kind,
            &format!("{:?}_{:02}", sp.kind, i + 1),
            sp.pos,
            sp.yaw,
            sp.scale,
        ) {
            Ok(p) => p,
            Err(err) => {
                root.free();
                return Err(err);
            }
        };
        chaos_props.add_child(&prop);
    }

    Ok(root)
}

/// Instantiate a primary catalogue asset at `(pos, yaw_rad, scale)` and every separated companion
/// from `recipe` as sibling `ExtResource` instances under `parent`.
///
/// Accepts both companion-only slices (`LOG_CABIN_COMPANIONS`, `SUBURBAN_HOUSE_COMPANIONS`,
/// `STRIP_SHOP_COMPANIONS`) and primary-included decomposition recipes (`APPLE_TREE_RECIPE`,
/// `CAMPFIRE_RECIPE`, `OUTDOOR_CAFE_TABLE_RECIPE`, `MARKET_STALL_RECIPE`) without duplicating
/// a leading `(primary, [0, 0, 0], yaw = 0)` entry.
#[allow(clippy::too_many_arguments)]
pub fn place_with_companions(
    parent: &mut Gd<Node3D>,
    catalog: &CatalogLibrary,
    primary: CatalogAssetId,
    name: &str,
    pos: Vector3,
    yaw_rad: f32,
    scale: f32,
    recipe: &[CompanionOffset],
) -> Result<(), String> {
    let primary_node = catalog.instantiate_at(
        primary,
        name,
        pos,
        Vector3::new(0.0, yaw_rad, 0.0),
        Vector3::splat(scale),
    )?;
    parent.add_child(&primary_node);

    let companions = match recipe.first() {
        Some(first)
            if first.asset == primary
                && first.local_pos_m == [0.0, 0.0, 0.0]
                && first.local_yaw_rad.abs() <= 1e-5
                && (first.local_scale[0] - 1.0).abs() <= 1e-4
                && (first.local_scale[1] - 1.0).abs() <= 1e-4
                && (first.local_scale[2] - 1.0).abs() <= 1e-4 =>
        {
            &recipe[1..]
        }
        _ => recipe,
    };

    if !companions.is_empty() {
        catalog.instantiate_companions(parent, name, pos, yaw_rad, scale, companions)?;
    }
    Ok(())
}

/// Collect pure gameplay spawn descriptors transformed by `(origin, yaw)` with zero Godot allocations.
pub fn collect_landmark_spawns(
    id: LandmarkId,
    origin: Vector3,
    yaw: f32,
) -> LandmarkGameplaySpawns {
    match id.spec().district {
        District::Frontier | District::Ocean => frontier::collect_frontier_spawns(id, origin, yaw),
        District::Rural => rural::collect_rural_spawns(id, origin, yaw),
        District::Rurban => rurban::collect_rurban_spawns(id, origin, yaw),
        District::Suburban | District::PeriUrban => {
            suburban::collect_suburban_spawns(id, origin, yaw)
        }
        District::Urban => urban::collect_urban_spawns(id, origin, yaw),
        District::Megalopolis => megalopolis::collect_megalopolis_spawns(id, origin, yaw),
    }
}

/// Spawn point metadata returned by hero landmark builders so the orchestrator can
/// wire physics props, ragdoll NPCs, vehicles, hoard dens, and special interactive gags cleanly.
#[derive(Debug, Clone)]
pub struct PropSpawn {
    pub kind: PropKind,
    pub pos: Vector3,
    pub yaw: f32,
    pub scale: f32,
    pub landmark: LandmarkId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PropKind {
    MarbleBust,
    Painting,
    VelvetStanchion,
    GlassCase,
    CoffeeCup,
    Apple,
    AppleBasket,
    CiderBarrel,
    HayBale,
    MilkCan,
    SeafoodCrate,
    FloppyFish,
    ShoppingCart,
    CanStack,
    BeachBall,
    GrillProp,
    RedSoloCupProp,
    PlanetOrb,
    ModelShip,
    Cannonball,
    Barrel,
    GolfBall,
    PottedPlant,
    Instrument,
    Balloon,
    TrafficCone,
    TrashCan,
    PizzaBox,
    Pumpkin,
    PieTray,
    Skateboard,
    Suitcase,
    LogBundle,
    SoccerBall,
    PicnicBasket,
    StoryRustyLadle,
    StoryCrackedTeacup,
    StoryOldPhoto,
    StoryGlowingTrophy,
    PuddleCone,
    ChecklistBoard,
    PinkFlamingo,
    BlankWhiteCube,
    LawnChair,
    PaperAirplane,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NpcActivity {
    Stroll,
    Jog,
    Perform,
    Hangout,
    GuardPatrol,
    ChickenPeck,
    /// Traverses the island-wide outdoor [`crate::world::pedestrian_paths::PedestrianGraph`].
    PathWalk,
    /// Roams through enterable landmark buildings, doorways, ramps, mezzanines, and courtyards.
    BuildingRoam,
    /// Grounded cheerful idle animation for the 30-person Island Cast Showcase Promenade.
    ShowcaseIdle,
}

impl NpcActivity {
    /// Canonical default ambient activity for a given NPC role.
    pub fn default_for_role(role: NpcRole) -> Self {
        match role {
            NpcRole::MuseumGuard => Self::GuardPatrol,
            NpcRole::Chicken => Self::ChickenPeck,
            NpcRole::Musician => Self::Perform,
            NpcRole::Skater | NpcRole::Hiker => Self::Jog,
            NpcRole::Chef | NpcRole::Fisherman | NpcRole::Patron | NpcRole::Farmer => Self::Hangout,
            NpcRole::Tourist | NpcRole::Shopper | NpcRole::Commuter => Self::Stroll,
        }
    }
}

#[derive(Debug, Clone)]
pub struct NpcSpawn {
    pub role: NpcRole,
    pub activity: NpcActivity,
    pub pos: Vector3,
    pub yaw: f32,
    pub landmark: LandmarkId,
}

impl NpcSpawn {
    /// Construct an NPC spawn using the canonical default activity for `role`.
    pub fn new(role: NpcRole, pos: Vector3, yaw: f32, landmark: LandmarkId) -> Self {
        Self {
            role,
            activity: NpcActivity::default_for_role(role),
            pos,
            yaw,
            landmark,
        }
    }

    /// Construct an NPC spawn with an explicit ambient activity override.
    pub fn with_activity(
        role: NpcRole,
        activity: NpcActivity,
        pos: Vector3,
        yaw: f32,
        landmark: LandmarkId,
    ) -> Self {
        Self {
            role,
            activity,
            pos,
            yaw,
            landmark,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NpcRole {
    MuseumGuard,
    Farmer,
    Patron,
    Tourist,
    Musician,
    Shopper,
    Chicken,
    Hiker,
    Chef,
    Skater,
    Commuter,
    Fisherman,
}

#[derive(Debug, Clone)]
pub struct GagTrigger {
    pub kind: GagKind,
    pub pos: Vector3,
    pub dir: Vector3,
    pub radius: f32,
    pub power: f32,
    pub label: &'static str,
    pub landmark: LandmarkId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GagKind {
    Trampoline,
    Geyser,
    SonicAmp,
    Cannon,
    FireAlarm,
    AquariumValve,
    BellShockwave,
    PinballBumper,
}

#[derive(Debug, Clone)]
pub struct HoardDenInfo {
    pub landmark: LandmarkId,
    pub pos: Vector3,
}

#[derive(Debug, Clone)]
pub struct SpinTarget {
    pub node: Gd<Node3D>,
    pub axis: Vector3,
    pub speed: f32,
}

/// Pure-Rust descriptor binding a baked spinner node name to its rotation axis and angular speed.
#[derive(Debug, Clone, Copy)]
pub struct SpinnerSpec {
    pub node_name: &'static str,
    pub axis: Vector3,
    pub speed: f32,
}

/// Pure gameplay spawn payload computed from `(id, origin, yaw)` with zero Godot allocations.
pub struct LandmarkGameplaySpawns {
    pub props: Vec<PropSpawn>,
    pub npcs: Vec<NpcSpawn>,
    pub gags: Vec<GagTrigger>,
    pub hoard_den: HoardDenInfo,
    pub spinners: Vec<SpinnerSpec>,
}

/// Transform a local offset relative to a landmark origin + facing yaw into world space.
#[inline]
pub fn local_to_world(origin: Vector3, yaw: f32, local: Vector3) -> Vector3 {
    let c = yaw.cos();
    let s = yaw.sin();
    // forward = (sin(yaw), 0, cos(yaw)); right = (cos(yaw), 0, -sin(yaw))
    origin + Vector3::new(local.x * c + local.z * s, local.y, -local.x * s + local.z * c)
}

#[inline]
pub fn local_dir_to_world(yaw: f32, local: Vector3) -> Vector3 {
    let c = yaw.cos();
    let s = yaw.sin();
    Vector3::new(local.x * c + local.z * s, local.y, -local.x * s + local.z * c).normalized()
}

/// Upcast a canonical `MaterialKey` palette entry into a Godot `Material` handle.
#[inline]
pub fn mat_ref(mats: &MaterialPalette, key: MaterialKey) -> Gd<Material> {
    mats.material(key).clone().upcast()
}

/// Resolve a `MaterialKey` slot index or virtual water shader slot into a Godot `Material`.
pub fn resolve_builder_material(slot: usize, mats: &MaterialPalette) -> Option<Gd<Material>> {
    if slot == SHADER_WATER_WATERFALL_SLOT {
        return Some(mats.water_waterfall.clone().upcast());
    }
    if slot == SHADER_WATER_POOL_SLOT {
        return Some(mats.water_pool.clone().upcast());
    }
    mats.material_by_slot(slot).map(|m| m.clone().upcast())
}

#[allow(clippy::too_many_arguments)]
fn attach_mesh_node(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    rot: Vector3,
    mesh: Gd<Mesh>,
    mat: &Gd<Material>,
    cast_shadow: bool,
    vis_range_end_m: f32,
) {
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name(name);
    mi.set_mesh(&mesh);
    mi.set_material_override(mat);
    mi.set_position(pos);
    mi.set_rotation(rot);
    if !cast_shadow {
        mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    }
    if vis_range_end_m > 0.0 {
        mi.set_visibility_range_end(vis_range_end_m);
    }
    parent.add_child(&mi);
}

#[allow(clippy::too_many_arguments)]
fn attach_static_body_part(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    rot: Vector3,
    mesh: Gd<Mesh>,
    shape: Gd<Shape3D>,
    mat: &Gd<Material>,
    cast_shadow: bool,
    vis_range_end_m: f32,
) {
    let mut body = StaticBody3D::new_alloc();
    body.set_name(name);
    body.set_position(pos);
    body.set_rotation(rot);
    body.set_meta("_edit_group_", &true.to_variant());

    let mut body_node: Gd<Node3D> = body.upcast();
    attach_mesh_node(
        &mut body_node,
        "Mesh",
        Vector3::ZERO,
        Vector3::ZERO,
        mesh,
        mat,
        cast_shadow,
        vis_range_end_m,
    );

    let mut cs = CollisionShape3D::new_alloc();
    cs.set_name("Collision");
    cs.set_shape(&shape);
    body_node.add_child(&cs);

    parent.add_child(&body_node);
}

/// Add a distinct named `BoxMesh` part, wrapped in a grouped `StaticBody3D` when `collide` is true.
#[allow(clippy::too_many_arguments)]
pub fn add_box_part(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    size: Vector3,
    rot: Vector3,
    mat: &Gd<Material>,
    cast_shadow: bool,
    collide: bool,
    vis_range_end_m: f32,
) {
    let mut mesh = BoxMesh::new_gd();
    mesh.set_size(size);
    let mesh_up: Gd<Mesh> = mesh.upcast();
    if collide {
        let mut shape = BoxShape3D::new_gd();
        shape.set_size(size);
        attach_static_body_part(
            parent,
            name,
            pos,
            rot,
            mesh_up,
            shape.upcast(),
            mat,
            cast_shadow,
            vis_range_end_m,
        );
    } else {
        attach_mesh_node(parent, name, pos, rot, mesh_up, mat, cast_shadow, vis_range_end_m);
    }
}

/// Add a distinct named `CylinderMesh` part, wrapped in a grouped `StaticBody3D` when `collide` is true.
#[allow(clippy::too_many_arguments)]
pub fn add_cyl_part(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    radius_top: f32,
    radius_bot: f32,
    height: f32,
    segs: i32,
    rot: Vector3,
    mat: &Gd<Material>,
    cast_shadow: bool,
    collide: bool,
    vis_range_end_m: f32,
) {
    let mut mesh = CylinderMesh::new_gd();
    mesh.set_top_radius(radius_top);
    mesh.set_bottom_radius(radius_bot);
    mesh.set_height(height);
    mesh.set_radial_segments(segs.max(3));
    mesh.set_rings(1);
    let mesh_up: Gd<Mesh> = mesh.upcast();
    if collide {
        let mut shape = CylinderShape3D::new_gd();
        shape.set_radius(radius_top.max(radius_bot));
        shape.set_height(height);
        attach_static_body_part(
            parent,
            name,
            pos,
            rot,
            mesh_up,
            shape.upcast(),
            mat,
            cast_shadow,
            vis_range_end_m,
        );
    } else {
        attach_mesh_node(parent, name, pos, rot, mesh_up, mat, cast_shadow, vis_range_end_m);
    }
}

/// Spawn a reusable `ReflectionProbe` (`UpdateMode::ONCE`) + warm shadowless `OmniLight3D` fill
/// to eliminate icy sky ambient washout inside enclosed landmarks.
pub fn add_interior_lighting(
    parent: &mut Gd<Node3D>,
    pos: Vector3,
    size: Vector3,
    energy: f32,
) {
    let warm = Color::from_rgb(
        INTERIOR_FILL_COLOR_RGB.0,
        INTERIOR_FILL_COLOR_RGB.1,
        INTERIOR_FILL_COLOR_RGB.2,
    );

    let mut probe = ReflectionProbe::new_alloc();
    probe.set_name("InteriorProbe");
    probe.set_position(pos);
    probe.set_size(size);
    probe.set_update_mode(ProbeUpdateMode::ONCE);
    probe.set_as_interior(true);
    probe.set_enable_box_projection(true);
    probe.set_ambient_mode(AmbientMode::COLOR);
    probe.set_ambient_color(warm);
    probe.set_ambient_color_energy(INTERIOR_PROBE_AMBIENT_ENERGY);
    probe.set_intensity(INTERIOR_PROBE_INTENSITY);
    probe.set_enable_shadows(false);
    parent.add_child(&probe);

    let mut fill = OmniLight3D::new_alloc();
    fill.set_name("InteriorFillLight");
    fill.set_position(pos);
    fill.set_color(warm);
    fill.set_param(LightParam::ENERGY, energy);
    fill.set_param(LightParam::RANGE, size.x.max(size.y).max(size.z) * 0.95);
    fill.set_shadow(false);
    parent.add_child(&fill);
}

/// Build an enterable room with default `VIS_RANGE_BUILDING_M` exterior visibility culling.
#[allow(clippy::too_many_arguments)]
pub fn add_enterable_room(
    parent: &mut Gd<Node3D>,
    name: &str,
    origin: Vector3,
    yaw: f32,
    width: f32,
    height: f32,
    depth: f32,
    wall_thick: f32,
    door_w: f32,
    door_h: f32,
    wall_slot: MaterialKey,
    floor_slot: MaterialKey,
    roof_slot: MaterialKey,
    vent_slot: MaterialKey,
    mats: &MaterialPalette,
) -> Gd<Node3D> {
    add_enterable_room_with_vis(
        parent,
        name,
        origin,
        yaw,
        width,
        height,
        depth,
        wall_thick,
        door_w,
        door_h,
        wall_slot,
        floor_slot,
        roof_slot,
        vent_slot,
        mats,
        VIS_RANGE_BUILDING_M,
    )
}

fn shell_pilaster_slot(wall_slot: MaterialKey) -> MaterialKey {
    match wall_slot {
        MaterialKey::Stone
        | MaterialKey::StoneDark
        | MaterialKey::Marble
        | MaterialKey::MarbleDark
        | MaterialKey::Steel
        | MaterialKey::SteelDark => MaterialKey::Stone,
        _ => MaterialKey::WoodDark,
    }
}

fn shell_cornice_slot(roof_slot: MaterialKey) -> MaterialKey {
    match roof_slot {
        MaterialKey::Stone | MaterialKey::Marble | MaterialKey::Steel | MaterialKey::SteelDark => {
            MaterialKey::Stone
        }
        _ => MaterialKey::WoodDark,
    }
}

/// Attach canonical chunky toy-box walnut doorway casing, stepped concrete threshold steps,
/// corner timber/stone pilasters, and overhanging stepped roof cornice trim to any enterable room.
///
/// All trim parts are non-colliding so interior doorway probes and ferret vents stay unobstructed.
#[allow(clippy::too_many_arguments)]
pub fn add_room_shell_trim(
    room: &mut Gd<Node3D>,
    width: f32,
    height: f32,
    depth: f32,
    wall_thick: f32,
    door_w: f32,
    door_h: f32,
    wall_slot: MaterialKey,
    roof_slot: MaterialKey,
    mats: &MaterialPalette,
    detail_vis_range_m: f32,
    exterior_vis_range_m: f32,
) {
    let mut trim = Node3D::new_alloc();
    trim.set_name("ShellTrim");

    let walnut = mat_ref(mats, MaterialKey::WoodDark);
    let step_mat = mat_ref(mats, MaterialKey::Sidewalk);
    let pilaster_mat = mat_ref(mats, shell_pilaster_slot(wall_slot));
    let cornice_mat = mat_ref(mats, shell_cornice_slot(roof_slot));
    let front_z = depth * 0.5;
    let front_outer_z = front_z + wall_thick * 0.5;

    // Thick walnut doorway jambs, lintel, and stepped overhanging brow cap.
    let jamb_x = door_w * 0.5 + DOOR_TRIM_JAMB_W_M * 0.5;
    let jamb_d = wall_thick + 0.16;
    for (name, sx) in [("DoorJambLeft", -jamb_x), ("DoorJambRight", jamb_x)] {
        add_box_part(
            &mut trim,
            name,
            Vector3::new(sx, door_h * 0.5, front_z),
            Vector3::new(DOOR_TRIM_JAMB_W_M, door_h, jamb_d),
            Vector3::ZERO,
            &walnut,
            false,
            false,
            detail_vis_range_m,
        );
    }
    add_box_part(
        &mut trim,
        "DoorLintel",
        Vector3::new(0.0, door_h + DOOR_TRIM_LINTEL_H_M * 0.5, front_z),
        Vector3::new(door_w + DOOR_TRIM_JAMB_W_M * 2.0 + 0.14, DOOR_TRIM_LINTEL_H_M, wall_thick + 0.20),
        Vector3::ZERO,
        &walnut,
        false,
        false,
        detail_vis_range_m,
    );
    add_box_part(
        &mut trim,
        "DoorLintelCap",
        Vector3::new(0.0, door_h + DOOR_TRIM_LINTEL_H_M + DOOR_TRIM_CAP_H_M * 0.5, front_z),
        Vector3::new(door_w + DOOR_TRIM_JAMB_W_M * 2.0 + 0.34, DOOR_TRIM_CAP_H_M, wall_thick + 0.30),
        Vector3::ZERO,
        &walnut,
        false,
        false,
        detail_vis_range_m,
    );

    // Two chunky stepped concrete threshold treads leading smoothly up to floor y = 0.24 m.
    add_box_part(
        &mut trim,
        "ThresholdStepUpper",
        Vector3::new(
            0.0,
            THRESHOLD_STEP_UPPER_H_M * 0.5,
            front_outer_z + THRESHOLD_STEP_UPPER_D_M * 0.5,
        ),
        Vector3::new(door_w + 0.64, THRESHOLD_STEP_UPPER_H_M, THRESHOLD_STEP_UPPER_D_M),
        Vector3::ZERO,
        &step_mat,
        false,
        false,
        detail_vis_range_m,
    );
    add_box_part(
        &mut trim,
        "ThresholdStepLower",
        Vector3::new(
            0.0,
            THRESHOLD_STEP_LOWER_H_M * 0.5,
            front_outer_z + THRESHOLD_STEP_UPPER_D_M + THRESHOLD_STEP_LOWER_D_M * 0.5 - 0.02,
        ),
        Vector3::new(door_w + 1.00, THRESHOLD_STEP_LOWER_H_M, THRESHOLD_STEP_LOWER_D_M),
        Vector3::ZERO,
        &step_mat,
        false,
        false,
        detail_vis_range_m,
    );

    // Corner pilasters wrapping wall seams cleanly with subtle proud relief.
    let pil_w = (width.min(depth) * 0.028).clamp(0.24, 0.42);
    let pil_x = width * 0.5 + wall_thick * 0.18;
    let pil_z = depth * 0.5 + wall_thick * 0.18;
    for (name, cx, cz) in [
        ("CornerPilaster_NW", -pil_x, -pil_z),
        ("CornerPilaster_NE", pil_x, -pil_z),
        ("CornerPilaster_SW", -pil_x, pil_z),
        ("CornerPilaster_SE", pil_x, pil_z),
    ] {
        add_box_part(
            &mut trim,
            name,
            Vector3::new(cx, height * 0.5, cz),
            Vector3::new(pil_w, height, pil_w),
            Vector3::ZERO,
            &pilaster_mat,
            false,
            false,
            exterior_vis_range_m,
        );
    }

    // Overhanging stepped roof cornice trim wrapping all four facades.
    let cornice_y = height - CORNICE_HEIGHT_M * 0.42;
    let lip_y = cornice_y - (CORNICE_HEIGHT_M + CORNICE_LIP_HEIGHT_M) * 0.5;
    let span_x = width + 0.76;
    let span_z = depth + 0.76;
    for (name, pos, size) in [
        ("CorniceFront", Vector3::new(0.0, cornice_y, front_z + 0.22), Vector3::new(span_x, CORNICE_HEIGHT_M, CORNICE_DEPTH_M)),
        ("CorniceBack", Vector3::new(0.0, cornice_y, -front_z - 0.22), Vector3::new(span_x, CORNICE_HEIGHT_M, CORNICE_DEPTH_M)),
        ("CorniceLeft", Vector3::new(-width * 0.5 - 0.22, cornice_y, 0.0), Vector3::new(CORNICE_DEPTH_M, CORNICE_HEIGHT_M, span_z)),
        ("CorniceRight", Vector3::new(width * 0.5 + 0.22, cornice_y, 0.0), Vector3::new(CORNICE_DEPTH_M, CORNICE_HEIGHT_M, span_z)),
        ("CorniceLipFront", Vector3::new(0.0, lip_y, front_z + 0.14), Vector3::new(width + 0.56, CORNICE_LIP_HEIGHT_M, 0.22)),
        ("CorniceLipBack", Vector3::new(0.0, lip_y, -front_z - 0.14), Vector3::new(width + 0.56, CORNICE_LIP_HEIGHT_M, 0.22)),
        ("CorniceLipLeft", Vector3::new(-width * 0.5 - 0.14, lip_y, 0.0), Vector3::new(0.22, CORNICE_LIP_HEIGHT_M, depth + 0.56)),
        ("CorniceLipRight", Vector3::new(width * 0.5 + 0.14, lip_y, 0.0), Vector3::new(0.22, CORNICE_LIP_HEIGHT_M, depth + 0.56)),
    ] {
        add_box_part(
            &mut trim,
            name,
            pos,
            size,
            Vector3::ZERO,
            &cornice_mat,
            false,
            false,
            exterior_vis_range_m,
        );
    }

    room.add_child(&trim);
}

/// Build an enterable room with explicit exterior wall/roof visibility range (`0.0` = unlimited),
/// `VIS_RANGE_INTERIOR_M` floor, and `VIS_RANGE_DETAIL_M` ferret vent & shell trim.
#[allow(clippy::too_many_arguments)]
pub fn add_enterable_room_with_vis(
    parent: &mut Gd<Node3D>,
    name: &str,
    origin: Vector3,
    yaw: f32,
    width: f32,
    height: f32,
    depth: f32,
    wall_thick: f32,
    door_w: f32,
    door_h: f32,
    wall_slot: MaterialKey,
    floor_slot: MaterialKey,
    roof_slot: MaterialKey,
    vent_slot: MaterialKey,
    mats: &MaterialPalette,
    exterior_vis_range_m: f32,
) -> Gd<Node3D> {
    let mut room = Node3D::new_alloc();
    room.set_name(name);
    room.set_position(origin);
    room.set_rotation(Vector3::new(0.0, yaw, 0.0));

    let wall_shadow = !matches!(wall_slot, MaterialKey::GlassCyan | MaterialKey::GlassDome);
    let roof_shadow = !matches!(roof_slot, MaterialKey::GlassCyan | MaterialKey::GlassDome);
    let wall_mat = mat_ref(mats, wall_slot);
    let floor_mat = mat_ref(mats, floor_slot);
    let roof_mat = mat_ref(mats, roof_slot);
    let vent_mat = mat_ref(mats, vent_slot);

    add_box_part(
        &mut room,
        "Floor",
        Vector3::new(0.0, 0.12, 0.0),
        Vector3::new(width, 0.24, depth),
        Vector3::ZERO,
        &floor_mat,
        true,
        true,
        VIS_RANGE_INTERIOR_M,
    );
    add_box_part(
        &mut room,
        "Roof",
        Vector3::new(0.0, height + 0.18, 0.0),
        Vector3::new(width + 0.6, 0.36, depth + 0.6),
        Vector3::ZERO,
        &roof_mat,
        roof_shadow,
        true,
        exterior_vis_range_m,
    );

    let side_w = ((width - door_w) * 0.5).max(0.4);
    add_box_part(
        &mut room,
        "FrontWallLeft",
        Vector3::new(-(door_w + side_w) * 0.5, height * 0.5, depth * 0.5),
        Vector3::new(side_w, height, wall_thick),
        Vector3::ZERO,
        &wall_mat,
        wall_shadow,
        true,
        exterior_vis_range_m,
    );
    add_box_part(
        &mut room,
        "FrontWallRight",
        Vector3::new((door_w + side_w) * 0.5, height * 0.5, depth * 0.5),
        Vector3::new(side_w, height, wall_thick),
        Vector3::ZERO,
        &wall_mat,
        wall_shadow,
        true,
        exterior_vis_range_m,
    );
    if height > door_h + 0.2 {
        let lintel_h = height - door_h;
        add_box_part(
            &mut room,
            "FrontLintel",
            Vector3::new(0.0, door_h + lintel_h * 0.5, depth * 0.5),
            Vector3::new(door_w, lintel_h, wall_thick),
            Vector3::ZERO,
            &wall_mat,
            wall_shadow,
            true,
            exterior_vis_range_m,
        );
    }

    add_box_part(
        &mut room,
        "BackWall",
        Vector3::new(0.0, height * 0.5, -depth * 0.5),
        Vector3::new(width, height, wall_thick),
        Vector3::ZERO,
        &wall_mat,
        wall_shadow,
        true,
        exterior_vis_range_m,
    );

    let lw_half = (depth - VENT_WIDTH_M) * 0.5;
    add_box_part(
        &mut room,
        "LeftWallFront",
        Vector3::new(-width * 0.5, height * 0.5, (VENT_WIDTH_M + lw_half) * 0.5),
        Vector3::new(wall_thick, height, lw_half),
        Vector3::ZERO,
        &wall_mat,
        wall_shadow,
        true,
        exterior_vis_range_m,
    );
    add_box_part(
        &mut room,
        "LeftWallBack",
        Vector3::new(-width * 0.5, height * 0.5, -(VENT_WIDTH_M + lw_half) * 0.5),
        Vector3::new(wall_thick, height, lw_half),
        Vector3::ZERO,
        &wall_mat,
        wall_shadow,
        true,
        exterior_vis_range_m,
    );
    add_box_part(
        &mut room,
        "LeftVentLintel",
        Vector3::new(
            -width * 0.5,
            VENT_HEIGHT_M + (height - VENT_HEIGHT_M) * 0.5,
            0.0,
        ),
        Vector3::new(wall_thick, height - VENT_HEIGHT_M, VENT_WIDTH_M),
        Vector3::ZERO,
        &wall_mat,
        wall_shadow,
        true,
        exterior_vis_range_m,
    );
    add_box_part(
        &mut room,
        "RightWall",
        Vector3::new(width * 0.5, height * 0.5, 0.0),
        Vector3::new(wall_thick, height, depth),
        Vector3::ZERO,
        &wall_mat,
        wall_shadow,
        true,
        exterior_vis_range_m,
    );

    let mut vent_frame = Node3D::new_alloc();
    vent_frame.set_name("VentFrame");
    vent_frame.set_position(Vector3::new(-width * 0.5, 0.0, 0.0));
    add_box_part(
        &mut vent_frame,
        "TopTrim",
        Vector3::new(0.0, VENT_HEIGHT_M + 0.06, 0.0),
        Vector3::new(wall_thick + 0.25, 0.12, VENT_WIDTH_M + 0.25),
        Vector3::ZERO,
        &vent_mat,
        false,
        false,
        VIS_RANGE_DETAIL_M,
    );
    add_box_part(
        &mut vent_frame,
        "LeftTrim",
        Vector3::new(0.0, VENT_HEIGHT_M * 0.5, VENT_WIDTH_M * 0.5 + 0.06),
        Vector3::new(wall_thick + 0.25, VENT_HEIGHT_M, 0.12),
        Vector3::ZERO,
        &vent_mat,
        false,
        false,
        VIS_RANGE_DETAIL_M,
    );
    add_box_part(
        &mut vent_frame,
        "RightTrim",
        Vector3::new(0.0, VENT_HEIGHT_M * 0.5, -(VENT_WIDTH_M * 0.5 + 0.06)),
        Vector3::new(wall_thick + 0.25, VENT_HEIGHT_M, 0.12),
        Vector3::ZERO,
        &vent_mat,
        false,
        false,
        VIS_RANGE_DETAIL_M,
    );
    room.add_child(&vent_frame);
    add_room_shell_trim(
        &mut room,
        width,
        height,
        depth,
        wall_thick,
        door_w,
        door_h,
        wall_slot,
        roof_slot,
        mats,
        VIS_RANGE_DETAIL_M,
        exterior_vis_range_m,
    );

    parent.add_child(&room);
    room
}

/// Add a single solid tilted ramp `StaticBody3D` spanning `bottom` to `top`.
pub fn add_ramp_part(
    parent: &mut Gd<Node3D>,
    name: &str,
    bottom: Vector3,
    top: Vector3,
    width: f32,
    mat: &Gd<Material>,
    vis_range_end_m: f32,
) {
    let diff = top - bottom;
    let horiz = (diff.x * diff.x + diff.z * diff.z).sqrt();
    let len = diff.length();
    let mid = (bottom + top) * 0.5;
    let yaw = diff.x.atan2(diff.z);
    let pitch = -(diff.y.atan2(horiz.max(0.01)));
    add_box_part(
        parent,
        name,
        mid,
        Vector3::new(width, RAMP_THICKNESS_M, len),
        Vector3::new(pitch, yaw, 0.0),
        mat,
        true,
        true,
        vis_range_end_m,
    );
}

/// Add a split-rail fence node composed of modular 4.0 m catalogue panels end-to-end.
pub fn add_fence_line(
    parent: &mut Gd<Node3D>,
    name: &str,
    start: Vector3,
    end: Vector3,
    catalog: &CatalogLibrary,
) -> Result<(), String> {
    let diff = end - start;
    let horiz_len = (diff.x * diff.x + diff.z * diff.z).sqrt();
    if horiz_len < 1e-4 {
        return Ok(());
    }
    let yaw = diff.x.atan2(diff.z);
    let mid = (start + end) * 0.5;

    let mut fence = Node3D::new_alloc();
    fence.set_name(name);
    fence.set_position(mid);
    fence.set_rotation(Vector3::new(0.0, yaw, 0.0));

    let full_panels = (horiz_len / FENCE_PANEL_LEN_M).floor() as usize;
    let rem = horiz_len - full_panels as f32 * FENCE_PANEL_LEN_M;
    let mut offset = 0.0_f32;
    let mut idx = 0_usize;

    for _ in 0..full_panels {
        let seg_center = offset + FENCE_PANEL_LEN_M * 0.5;
        let t = seg_center / horiz_len;
        let local_y = start.lerp(end, t).y - mid.y;
        let local_z = -horiz_len * 0.5 + seg_center;
        idx += 1;
        let panel = match catalog.instantiate_at(
            CatalogAssetId::FencePanel4m,
            &format!("FencePanel_{idx:02}"),
            Vector3::new(0.0, local_y, local_z),
            Vector3::ZERO,
            Vector3::ONE,
        ) {
            Ok(p) => p,
            Err(err) => {
                fence.free();
                return Err(err);
            }
        };
        fence.add_child(&panel);
        offset += FENCE_PANEL_LEN_M;
    }

    if rem > FENCE_MIN_TAIL_M {
        let seg_center = offset + rem * 0.5;
        let t = seg_center / horiz_len;
        let local_y = start.lerp(end, t).y - mid.y;
        let local_z = -horiz_len * 0.5 + seg_center;
        idx += 1;
        let panel = match catalog.instantiate_at(
            CatalogAssetId::FencePanel4m,
            &format!("FencePanel_{idx:02}"),
            Vector3::new(0.0, local_y, local_z),
            Vector3::ZERO,
            Vector3::new(1.0, 1.0, rem / FENCE_PANEL_LEN_M),
        ) {
            Ok(p) => p,
            Err(err) => {
                fence.free();
                return Err(err);
            }
        };
        fence.add_child(&panel);
    }

    parent.add_child(&fence);
    Ok(())
}

/// Add a trampoline pad catalogue asset scaled horizontally to match `radius`.
pub fn add_trampoline_pad(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    radius: f32,
    catalog: &CatalogLibrary,
) -> Result<(), String> {
    let sx = radius / TRAMPOLINE_BASE_RADIUS_M;
    let node = catalog.instantiate_at(
        CatalogAssetId::TrampolinePad,
        name,
        pos,
        Vector3::ZERO,
        Vector3::new(sx, 1.0, sx),
    )?;
    parent.add_child(&node);
    Ok(())
}

/// Add a geyser pad catalogue asset scaled horizontally to match `radius`.
pub fn add_geyser_pad(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    radius: f32,
    catalog: &CatalogLibrary,
) -> Result<(), String> {
    let sx = radius / GEYSER_BASE_RADIUS_M;
    let node = catalog.instantiate_at(
        CatalogAssetId::GeyserPad,
        name,
        pos,
        Vector3::ZERO,
        Vector3::new(sx, 1.0, sx),
    )?;
    parent.add_child(&node);
    Ok(())
}

/// Add a fort cannon catalogue asset oriented by `yaw`.
pub fn add_cannon(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    yaw: f32,
    catalog: &CatalogLibrary,
) -> Result<(), String> {
    let node = catalog.instantiate_at(
        CatalogAssetId::FortCannon,
        name,
        pos,
        Vector3::new(0.0, yaw, 0.0),
        Vector3::ONE,
    )?;
    parent.add_child(&node);
    Ok(())
}

/// Add a classical museum pedestal catalogue asset scaled vertically to match `height`.
pub fn add_pedestal(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    height: f32,
    catalog: &CatalogLibrary,
) -> Result<(), String> {
    let sy = height / PEDESTAL_BASE_HEIGHT_M;
    let node = catalog.instantiate_at(
        CatalogAssetId::MuseumPedestal,
        name,
        pos,
        Vector3::ZERO,
        Vector3::new(1.0, sy, 1.0),
    )?;
    parent.add_child(&node);
    Ok(())
}

/// Pure-Rust rule checking whether a landmark-local tree position sits on non-natural paved ground
/// and returning `(needs_planter, adjusted_local_pos)`.
pub fn resolve_landmark_tree_placement(
    map: &IslandMap,
    id: LandmarkId,
    local_pos: [f32; 3],
) -> (bool, [f32; 3]) {
    let spec = id.spec();
    let world = local_to_world(
        Vector3::new(spec.x, 0.0, spec.z),
        spec.yaw,
        Vector3::new(local_pos[0], local_pos[1], local_pos[2]),
    );
    if is_natural_tree_ground(map, world.x, world.z) {
        (false, local_pos)
    } else {
        (
            true,
            [local_pos[0], local_pos[1] + TREE_PLANTER_TRUNK_SEAT_Y_M, local_pos[2]],
        )
    }
}

fn is_landmark_tree_node_name(name: &str) -> bool {
    (name.starts_with("PineTree_") || name.starts_with("OakTree_") || name.starts_with("AppleTree_"))
        && !name.contains("_Apple")
        && !name.ends_with("_Planter")
}

/// Ensure every tree child placed inside a landmark scene sits inside a [`CatalogAssetId::TreePlanter`]
/// whenever its world XZ lies on non-natural paved ground.
fn apply_landmark_tree_planters(
    id: LandmarkId,
    root: &mut Gd<Node3D>,
    catalog: &CatalogLibrary,
) -> Result<(), String> {
    let count = root.get_child_count();
    let mut trees = Vec::new();
    for i in 0..count {
        let Some(node) = root.get_child(i) else {
            continue;
        };
        let Ok(node3d) = node.try_cast::<Node3D>() else {
            continue;
        };
        let name = node3d.get_name().to_string();
        if is_landmark_tree_node_name(&name) {
            trees.push((name, node3d));
        }
    }
    if trees.is_empty() {
        return Ok(());
    }

    let map = IslandMap::new();
    let mut lifted_apple_prefixes = Vec::new();
    for (name, mut tree_node) in trees {
        let pos = tree_node.get_position();
        let (needs_planter, adj) =
            resolve_landmark_tree_placement(&map, id, [pos.x, pos.y, pos.z]);
        if !needs_planter {
            continue;
        }
        let planter = catalog.instantiate_at(
            CatalogAssetId::TreePlanter,
            &format!("{name}_Planter"),
            pos,
            Vector3::ZERO,
            Vector3::ONE,
        )?;
        root.add_child(&planter);
        tree_node.set_position(Vector3::new(adj[0], adj[1], adj[2]));
        if name.starts_with("AppleTree_") {
            lifted_apple_prefixes.push(format!("{name}_Apple"));
        }
    }

    if !lifted_apple_prefixes.is_empty() {
        let total = root.get_child_count();
        for i in 0..total {
            let Some(node) = root.get_child(i) else {
                continue;
            };
            let Ok(mut node3d) = node.try_cast::<Node3D>() else {
                continue;
            };
            let cname = node3d.get_name().to_string();
            if lifted_apple_prefixes.iter().any(|p| cname.starts_with(p)) {
                let mut cpos = node3d.get_position();
                cpos.y += TREE_PLANTER_TRUNK_SEAT_Y_M;
                node3d.set_position(cpos);
            }
        }
    }
    Ok(())
}

/// Add a pine, oak, or decomposed apple (`TreeOak` + `HangingApple` siblings) tree scaled uniformly
/// by `scale`, optionally seating it inside a canonical [`CatalogAssetId::TreePlanter`].
#[allow(clippy::too_many_arguments)]
pub fn add_tree_part_with_planter(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    scale: f32,
    is_pine: bool,
    is_apple: bool,
    needs_planter: bool,
    catalog: &CatalogLibrary,
) -> Result<(), String> {
    let tree_pos = if needs_planter {
        let planter = catalog.instantiate_at(
            CatalogAssetId::TreePlanter,
            &format!("{name}_Planter"),
            pos,
            Vector3::ZERO,
            Vector3::ONE,
        )?;
        parent.add_child(&planter);
        Vector3::new(pos.x, pos.y + TREE_PLANTER_TRUNK_SEAT_Y_M, pos.z)
    } else {
        pos
    };
    if !is_pine && is_apple {
        return place_with_companions(
            parent,
            catalog,
            CatalogAssetId::TreeOak,
            name,
            tree_pos,
            0.0,
            scale,
            APPLE_TREE_RECIPE,
        );
    }
    let id = if is_pine {
        CatalogAssetId::TreePine
    } else {
        CatalogAssetId::TreeOak
    };
    let node = catalog.instantiate_at(id, name, tree_pos, Vector3::ZERO, Vector3::splat(scale))?;
    parent.add_child(&node);
    Ok(())
}

/// Add a pine, oak, or decomposed apple (`TreeOak` + `HangingApple` siblings) tree scaled uniformly by `scale`.
/// [`build_landmark_static_scene`] subsequently wraps any tree landing on non-natural paved ground in a [`CatalogAssetId::TreePlanter`].
pub fn add_tree_part(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    scale: f32,
    is_pine: bool,
    is_apple: bool,
    catalog: &CatalogLibrary,
) -> Result<(), String> {
    add_tree_part_with_planter(parent, name, pos, scale, is_pine, is_apple, false, catalog)
}

/// Spawn a low-poly `MeshInstance3D` directly using a cached mesh.
#[allow(clippy::too_many_arguments)]
pub fn add_cached_mesh(
    parent: &mut Gd<Node3D>,
    name: &str,
    mesh: &Gd<ArrayMesh>,
    pos: Vector3,
    scale: Vector3,
    rot: Vector3,
    mat: &Gd<Material>,
    cast_shadow: bool,
    vis_range_end_m: f32,
) -> Gd<MeshInstance3D> {
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name(name);
    mi.set_mesh(mesh);
    mi.set_material_override(mat);
    mi.set_position(pos);
    mi.set_scale(scale);
    mi.set_rotation(rot);
    if !cast_shadow {
        mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    }
    if vis_range_end_m > 0.0 {
        mi.set_visibility_range_end(vis_range_end_m);
    }
    parent.add_child(&mi);
    mi
}

/// Instantiate the Secret Hoard Den catalogue asset named `"HoardDen"` at `local_pos`.
pub fn build_hoard_den_node(
    parent: &mut Gd<Node3D>,
    local_pos: Vector3,
    catalog: &CatalogLibrary,
) -> Result<(), String> {
    let den = catalog.instantiate_at(
        CatalogAssetId::HoardDen,
        "HoardDen",
        local_pos,
        Vector3::ZERO,
        Vector3::ONE,
    )?;
    parent.add_child(&den);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collect_landmark_spawns_populates_spinner_specs_and_transforms_hoard() {
        let origin = Vector3::new(100.0, 10.0, -50.0);
        let yaw = std::f32::consts::FRAC_PI_2;
        let expected_spinners = [
            (LandmarkId::RedBarnWindmill, "WindmillBlades"),
            (LandmarkId::CoastalLighthouse, "BeamHub"),
            (LandmarkId::CoastalLighthouse, megalopolis::LIGHTHOUSE_VENT_FAN_NAME),
            (LandmarkId::ObservationDome, "TelescopeHub"),
            (LandmarkId::ObservationDome, megalopolis::DOME_VENT_FAN_NAMES[0]),
            (LandmarkId::ObservationDome, megalopolis::DOME_VENT_FAN_NAMES[1]),
            (LandmarkId::ClockTowerPlaza, "ClockGearHub"),
            (LandmarkId::CarnivalPier, "FerrisWheelHub"),
            (LandmarkId::TimberMill, "SawWheelHub"),
            (LandmarkId::MetroSkybridgePlaza, "RadarDishHub"),
            (LandmarkId::CityArtMuseum, urban::MUSEUM_VENT_FAN_NAME),
        ];
        for (id, expected_name) in expected_spinners {
            let spawns = collect_landmark_spawns(id, origin, yaw);
            assert!(
                spawns.spinners.iter().any(|s| s.node_name == expected_name),
                "Missing spinner '{expected_name}' for {id:?}"
            );
            let h = id.spec().hoard_offset;
            let expected_pos = local_to_world(origin, yaw, Vector3::new(h[0], h[1], h[2]));
            assert!((spawns.hoard_den.pos - expected_pos).length() < 1e-4);
        }
    }

    #[test]
    fn all_landmarks_populate_dense_props_npcs_and_cover_every_role_and_new_prop() {
        use std::collections::HashSet;
        let mut total_props = 0_usize;
        let mut total_npcs = 0_usize;
        let mut roles = HashSet::new();
        let mut props_seen = HashSet::new();
        for id in LandmarkId::ALL {
            let s = collect_landmark_spawns(id, Vector3::ZERO, 0.0);
            total_props += s.props.len();
            total_npcs += s.npcs.len();
            for p in &s.props {
                props_seen.insert(p.kind);
            }
            for n in &s.npcs {
                roles.insert(n.role);
            }
        }
        assert!(total_props >= 340, "Expected >= 340 total props, got {total_props}");
        assert!(total_npcs >= 125, "Expected >= 125 total NPCs, got {total_npcs}");
        assert_eq!(roles.len(), 12, "Expected all 12 NpcRole variants to spawn");
        for kind in [
            PropKind::TrafficCone,
            PropKind::TrashCan,
            PropKind::PizzaBox,
            PropKind::Pumpkin,
            PropKind::PieTray,
            PropKind::Skateboard,
            PropKind::Suitcase,
            PropKind::LogBundle,
            PropKind::SoccerBall,
            PropKind::PicnicBasket,
        ] {
            assert!(props_seen.contains(&kind), "New PropKind {kind:?} never spawned");
        }
    }

    #[test]
    fn landmark_tree_placement_wraps_paved_courtyards_only() {
        let map = IslandMap::new();
        // Natural Frontier/Rural landmarks stay bare-rooted.
        let (lookout_planter, lookout_pos) =
            resolve_landmark_tree_placement(&map, LandmarkId::FireLookout, [-14.0, 0.0, -10.0]);
        assert!(!lookout_planter);
        assert_eq!(lookout_pos, [-14.0, 0.0, -10.0]);

        let (orchard_planter, orchard_pos) =
            resolve_landmark_tree_placement(&map, LandmarkId::AppleOrchardMarket, [15.0, 0.0, -2.0]);
        assert!(!orchard_planter);
        assert_eq!(orchard_pos, [15.0, 0.0, -2.0]);

        // Paved Urban/Megalopolis landmark courtyards receive planters & trunk Y lift.
        for id in [
            LandmarkId::CityArtMuseum,
            LandmarkId::FountainSquare,
            LandmarkId::HistoricFort,
            LandmarkId::ObservationDome,
        ] {
            let (needs_planter, adj) = resolve_landmark_tree_placement(&map, id, [4.0, 0.0, 4.0]);
            assert!(needs_planter, "{id:?} courtyard tree must receive TreePlanter");
            assert!((adj[1] - TREE_PLANTER_TRUNK_SEAT_Y_M).abs() < 1e-4);
        }
    }
}
