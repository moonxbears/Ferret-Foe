//! Shared architectural primitives, spawn descriptors, interior lighting, batched room/kit helpers,
//! and district dispatcher for all 27 hero landmarks.

pub mod frontier;
pub mod megalopolis;
pub mod rural;
pub mod rurban;
pub mod suburban;
pub mod urban;

use crate::world::island_map::District;
use crate::world::landmarks::LandmarkId;
use crate::world::materials::{MaterialKey, MaterialPalette};
use crate::world::mesh_batch::{ColliderShape, DEFAULT_CYL_SEGS, LOW_POLY_CYL_SEGS, StaticMeshBatcher};
use crate::world::mesh_cache::MeshCache;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::light_3d::Param as LightParam;
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::reflection_probe::{AmbientMode, UpdateMode as ProbeUpdateMode};
use godot::classes::{
    BoxMesh, BoxShape3D, CollisionShape3D, CylinderMesh, CylinderShape3D, Material,
    MeshInstance3D, MultiMesh, MultiMeshInstance3D, Node3D, OmniLight3D, ReflectionProbe,
    StandardMaterial3D, StaticBody3D,
};
use godot::prelude::*;

/// Virtual batch slots for shader-driven translucent water/waterfall panels inside landmarks.
pub const SHADER_WATER_WATERFALL_SLOT: usize = MaterialKey::COUNT;
pub const SHADER_WATER_POOL_SLOT: usize = MaterialKey::COUNT + 1;

const INTERIOR_FILL_COLOR_RGB: (f32, f32, f32) = (1.0, 0.92, 0.78);
const INTERIOR_PROBE_AMBIENT_ENERGY: f32 = 0.35;
const INTERIOR_PROBE_INTENSITY: f32 = 0.85;

/// Build a complete streamed hero landmark using shared `MaterialPalette` and `MeshCache` assets.
pub fn build_landmark(
    id: LandmarkId,
    origin: Vector3,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> LandmarkBuildOutput {
    let spec = id.spec();
    match spec.district {
        District::Frontier | District::Ocean => {
            frontier::build_frontier_landmark(id, origin, spec.yaw, mats, mesh_cache)
        }
        District::Rural => rural::build_rural_landmark(id, origin, spec.yaw, mats, mesh_cache),
        District::Rurban => rurban::build_rurban_landmark(id, origin, spec.yaw, mats, mesh_cache),
        District::Suburban | District::PeriUrban => {
            suburban::build_suburban_landmark(id, origin, spec.yaw, mats, mesh_cache)
        }
        District::Urban => urban::build_urban_landmark(id, origin, spec.yaw, mats, mesh_cache),
        District::Megalopolis => {
            megalopolis::build_megalopolis_landmark(id, origin, spec.yaw, mats, mesh_cache)
        }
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
}

#[derive(Debug, Clone)]
pub struct NpcSpawn {
    pub role: NpcRole,
    pub pos: Vector3,
    pub yaw: f32,
    pub landmark: LandmarkId,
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

pub struct LandmarkBuildOutput {
    pub root: Gd<Node3D>,
    pub props: Vec<PropSpawn>,
    pub npcs: Vec<NpcSpawn>,
    pub gags: Vec<GagTrigger>,
    pub hoard_den: HoardDenInfo,
    pub spinners: Vec<SpinTarget>,
}

/// Local offset + Y-axis rotation cursor for folding sub-structures (cabins, houses, cannons)
/// straight into a landmark's single `StaticMeshBatcher`.
#[derive(Debug, Clone, Copy)]
pub struct RoomTransform {
    pub origin: [f32; 3],
    pub yaw: f32,
}

impl RoomTransform {
    pub const IDENTITY: Self = Self {
        origin: [0.0; 3],
        yaw: 0.0,
    };

    #[inline]
    pub fn new(origin: [f32; 3], yaw: f32) -> Self {
        Self { origin, yaw }
    }

    #[inline]
    fn world_pos(&self, local: [f32; 3]) -> [f32; 3] {
        let (s, c) = self.yaw.sin_cos();
        [
            self.origin[0] + local[0] * c + local[2] * s,
            self.origin[1] + local[1],
            self.origin[2] - local[0] * s + local[2] * c,
        ]
    }

    #[inline]
    fn world_rot(&self, local_rot: [f32; 3]) -> [f32; 3] {
        // YXZ order: Ry(parent_yaw) * (Ry(local_yaw) * Rx * Rz) = Ry(parent_yaw + local_yaw) * Rx * Rz
        [local_rot[0], local_rot[1] + self.yaw, local_rot[2]]
    }

    pub fn add_box(
        &self,
        batch: &mut StaticMeshBatcher,
        pos: [f32; 3],
        size: [f32; 3],
        rot: [f32; 3],
        slot: MaterialKey,
        cast_shadow: bool,
        collide: bool,
    ) {
        batch.add_box(
            self.world_pos(pos),
            size,
            self.world_rot(rot),
            slot as usize,
            cast_shadow,
            collide,
        );
    }

    pub fn add_shader_box(
        &self,
        batch: &mut StaticMeshBatcher,
        pos: [f32; 3],
        size: [f32; 3],
        rot: [f32; 3],
        slot: usize,
        cast_shadow: bool,
    ) {
        batch.add_box(
            self.world_pos(pos),
            size,
            self.world_rot(rot),
            slot,
            cast_shadow,
            false,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_cyl(
        &self,
        batch: &mut StaticMeshBatcher,
        pos: [f32; 3],
        rt: f32,
        rb: f32,
        h: f32,
        segs: usize,
        rot: [f32; 3],
        slot: MaterialKey,
        cast_shadow: bool,
        collide: bool,
    ) {
        batch.add_cylinder(
            self.world_pos(pos),
            rt,
            rb,
            h,
            segs,
            self.world_rot(rot),
            slot as usize,
            cast_shadow,
            collide,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_shader_cyl(
        &self,
        batch: &mut StaticMeshBatcher,
        pos: [f32; 3],
        rt: f32,
        rb: f32,
        h: f32,
        segs: usize,
        slot: usize,
        cast_shadow: bool,
    ) {
        batch.add_cylinder(
            self.world_pos(pos),
            rt,
            rb,
            h,
            segs,
            self.world_rot([0.0; 3]),
            slot,
            cast_shadow,
            false,
        );
    }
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

/// Resolve a `StaticMeshBatcher` slot index into a Godot `Material`.
pub fn resolve_builder_material(slot: usize, mats: &MaterialPalette) -> Option<Gd<Material>> {
    if slot == SHADER_WATER_WATERFALL_SLOT {
        return Some(mats.water_waterfall.clone().upcast());
    }
    if slot == SHADER_WATER_POOL_SLOT {
        return Some(mats.water_pool.clone().upcast());
    }
    mats.material_by_slot(slot).map(|m| m.clone().upcast())
}

/// Flush a landmark's accumulated static batch onto `root` (1 draw call per `(material, shadow)` bucket
/// + 1 consolidated `StaticBody3D` for all solid colliders).
pub fn flush_landmark_batch(
    batch: &StaticMeshBatcher,
    root: &mut Gd<Node3D>,
    prefix: &str,
    mats: &MaterialPalette,
) {
    batch.flush_to_godot(root, prefix, |slot| resolve_builder_material(slot, mats));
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

/// Fold an enterable room (floor, roof, doorway cutout, ferret vent opening) into `batch`.
#[allow(clippy::too_many_arguments)]
pub fn batch_enterable_room(
    batch: &mut StaticMeshBatcher,
    xf: RoomTransform,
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
) {
    let wall_shadow = !matches!(wall_slot, MaterialKey::GlassCyan | MaterialKey::GlassDome);
    let roof_shadow = !matches!(roof_slot, MaterialKey::GlassCyan | MaterialKey::GlassDome);

    xf.add_box(batch, [0.0, 0.12, 0.0], [width, 0.24, depth], [0.0; 3], floor_slot, true, true);
    xf.add_box(
        batch,
        [0.0, height + 0.18, 0.0],
        [width + 0.6, 0.36, depth + 0.6],
        [0.0; 3],
        roof_slot,
        roof_shadow,
        true,
    );

    let side_w = ((width - door_w) * 0.5).max(0.4);
    xf.add_box(
        batch,
        [-(door_w + side_w) * 0.5, height * 0.5, depth * 0.5],
        [side_w, height, wall_thick],
        [0.0; 3],
        wall_slot,
        wall_shadow,
        true,
    );
    xf.add_box(
        batch,
        [(door_w + side_w) * 0.5, height * 0.5, depth * 0.5],
        [side_w, height, wall_thick],
        [0.0; 3],
        wall_slot,
        wall_shadow,
        true,
    );
    if height > door_h + 0.2 {
        let lintel_h = height - door_h;
        xf.add_box(
            batch,
            [0.0, door_h + lintel_h * 0.5, depth * 0.5],
            [door_w, lintel_h, wall_thick],
            [0.0; 3],
            wall_slot,
            wall_shadow,
            true,
        );
    }

    xf.add_box(
        batch,
        [0.0, height * 0.5, -depth * 0.5],
        [width, height, wall_thick],
        [0.0; 3],
        wall_slot,
        wall_shadow,
        true,
    );

    let vent_w = 1.1;
    let vent_h = 0.72;
    let lw_half = (depth - vent_w) * 0.5;
    xf.add_box(
        batch,
        [-width * 0.5, height * 0.5, (vent_w + lw_half) * 0.5],
        [wall_thick, height, lw_half],
        [0.0; 3],
        wall_slot,
        wall_shadow,
        true,
    );
    xf.add_box(
        batch,
        [-width * 0.5, height * 0.5, -(vent_w + lw_half) * 0.5],
        [wall_thick, height, lw_half],
        [0.0; 3],
        wall_slot,
        wall_shadow,
        true,
    );
    xf.add_box(
        batch,
        [-width * 0.5, vent_h + (height - vent_h) * 0.5, 0.0],
        [wall_thick, height - vent_h, vent_w],
        [0.0; 3],
        wall_slot,
        wall_shadow,
        true,
    );
    // Glowing cyan vent frame (thin trim -> shadow OFF)
    xf.add_box(
        batch,
        [-width * 0.5, vent_h + 0.06, 0.0],
        [wall_thick + 0.25, 0.12, vent_w + 0.25],
        [0.0; 3],
        vent_slot,
        false,
        false,
    );
    xf.add_box(
        batch,
        [width * 0.5, height * 0.5, 0.0],
        [wall_thick, height, depth],
        [0.0; 3],
        wall_slot,
        wall_shadow,
        true,
    );
}

/// Fold a ramp between `bottom` and `top` into `batch`.
pub fn batch_ramp(
    batch: &mut StaticMeshBatcher,
    bottom: [f32; 3],
    top: [f32; 3],
    width: f32,
    slot: MaterialKey,
) {
    batch.add_ramp(bottom, top, width, 0.30, slot as usize, true);
}

/// Fold a split-rail fence segment into `batch` (thin posts skip shadow casting).
pub fn batch_fence_line(batch: &mut StaticMeshBatcher, start: Vector3, end: Vector3) {
    let diff = end - start;
    let len = diff.length();
    let yaw = diff.x.atan2(diff.z);
    let mid = (start + end) * 0.5;
    batch.add_box(
        [mid.x, mid.y + 0.95, mid.z],
        [0.14, 0.14, len],
        [0.0, yaw, 0.0],
        MaterialKey::WoodPlank as usize,
        false,
        true,
    );
    batch.add_box(
        [mid.x, mid.y + 0.45, mid.z],
        [0.14, 0.14, len],
        [0.0, yaw, 0.0],
        MaterialKey::WoodPlank as usize,
        false,
        true,
    );
    let posts = (len / 4.0).ceil().max(1.0) as usize;
    for i in 0..=posts {
        let p = start.lerp(end, i as f32 / posts as f32);
        batch.add_box(
            [p.x, p.y + 0.65, p.z],
            [0.20, 1.3, 0.20],
            [0.0; 3],
            MaterialKey::WoodDark as usize,
            false,
            false,
        );
    }
}

/// Fold a trampoline frame + canonical blue mat (`MaterialKey::TrampolineBlue`) into `batch`.
pub fn batch_trampoline_pad(batch: &mut StaticMeshBatcher, pos: [f32; 3], radius: f32) {
    batch.add_cylinder(
        [pos[0], pos[1] + 0.45, pos[2]],
        radius,
        radius,
        0.25,
        DEFAULT_CYL_SEGS,
        [0.0; 3],
        MaterialKey::SteelDark as usize,
        true,
        true,
    );
    batch.add_cylinder(
        [pos[0], pos[1] + 0.58, pos[2]],
        radius * 0.86,
        radius * 0.86,
        0.12,
        DEFAULT_CYL_SEGS,
        [0.0; 3],
        MaterialKey::TrampolineBlue as usize,
        false,
        false,
    );
}

/// Fold a shadowless waterfall-shader geyser column into `batch`.
pub fn batch_geyser_pad(batch: &mut StaticMeshBatcher, pos: [f32; 3], radius: f32) {
    batch.add_cylinder(
        [pos[0], pos[1] + 3.0, pos[2]],
        radius * 0.45,
        radius,
        6.0,
        LOW_POLY_CYL_SEGS,
        [0.0; 3],
        SHADER_WATER_WATERFALL_SLOT,
        false,
        false,
    );
}

/// Fold a cannon carriage + barrel into `batch`.
pub fn batch_cannon(batch: &mut StaticMeshBatcher, pos: [f32; 3], yaw: f32) {
    let xf = RoomTransform::new(pos, yaw);
    xf.add_box(
        batch,
        [0.0, 0.55, 0.0],
        [1.2, 0.8, 1.8],
        [0.0; 3],
        MaterialKey::WoodDark,
        true,
        true,
    );
    xf.add_cyl(
        batch,
        [0.0, 1.25, 0.4],
        0.32,
        0.46,
        2.8,
        DEFAULT_CYL_SEGS,
        [std::f32::consts::FRAC_PI_2 - 0.35, 0.0, 0.0],
        MaterialKey::SteelDark,
        true,
        false,
    );
}

/// Fold a classical museum pedestal + trim cap into `batch`.
pub fn batch_pedestal(batch: &mut StaticMeshBatcher, pos: [f32; 3], height: f32) {
    batch.add_box(
        [pos[0], pos[1] + height * 0.5, pos[2]],
        [1.05, height, 1.05],
        [0.0; 3],
        MaterialKey::MarbleDark as usize,
        true,
        true,
    );
    batch.add_box(
        [pos[0], pos[1] + height - 0.06, pos[2]],
        [1.22, 0.14, 1.22],
        [0.0; 3],
        MaterialKey::Stone as usize,
        false,
        false,
    );
}

/// Spawn a single-surface vertex-colored low-poly tree (`foliage.gdshader`) and append its trunk
/// collider into `batch` (optional orchard apples batched separately via `apple_transforms`).
pub fn spawn_batched_tree(
    parent: &mut Gd<Node3D>,
    batch: &mut StaticMeshBatcher,
    pos: Vector3,
    scale: f32,
    is_pine: bool,
    apple_transforms: Option<&mut Vec<Transform3D>>,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) {
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_position(pos);
    mi.set_scale(Vector3::splat(scale));
    let mesh = if is_pine {
        &mesh_cache.tree_pine
    } else {
        &mesh_cache.tree_oak
    };
    mi.set_mesh(mesh);
    mi.set_material_override(&mats.foliage_shader_mat);
    parent.add_child(&mi);

    batch.add_collider(crate::world::mesh_batch::ColliderEntry {
        pos: [pos.x, pos.y + 1.5 * scale, pos.z],
        rot_yxz: [0.0; 3],
        shape: ColliderShape::Cylinder {
            radius: 0.36 * scale,
            height: 3.0 * scale,
        },
    });

    if let Some(apples) = apple_transforms {
        for (ax, ay, az) in [
            (1.4, 4.0, 1.1),
            (-1.2, 4.4, 1.2),
            (0.4, 3.6, -1.6),
            (-1.5, 3.9, -0.7),
        ] {
            apples.push(
                Transform3D::IDENTITY
                    .scaled_local(Vector3::splat(0.48 * scale))
                    .translated(pos + Vector3::new(ax * scale, ay * scale, az * scale)),
            );
        }
    }
}

/// Emit one shadowless `MultiMeshInstance3D` for all apples hanging on orchard trees.
pub fn spawn_apple_multimesh(
    parent: &mut Gd<Node3D>,
    transforms: &[Transform3D],
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) {
    if transforms.is_empty() {
        return;
    }
    let mut mm = MultiMesh::new_gd();
    mm.set_transform_format(TransformFormat::TRANSFORM_3D);
    mm.set_mesh(&mesh_cache.sphere_12x6);
    mm.set_instance_count(transforms.len() as i32);
    for (i, tf) in transforms.iter().enumerate() {
        mm.set_instance_transform(i as i32, *tf);
    }
    let mut mmi = MultiMeshInstance3D::new_alloc();
    mmi.set_name("OrchardApples");
    mmi.set_multimesh(&mm);
    mmi.set_material_override(&mats.apple_red);
    mmi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    parent.add_child(&mmi);
}

/// Spawn a shadowless low-poly `MeshInstance3D` directly using a cached mesh.
pub fn add_cached_mesh(
    parent: &mut Gd<Node3D>,
    name: &str,
    mesh: &Gd<godot::classes::ArrayMesh>,
    pos: Vector3,
    scale: Vector3,
    rot: Vector3,
    mat: &Gd<godot::classes::Material>,
    cast_shadow: bool,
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
    parent.add_child(&mi);
    mi
}

/// Cozy wooden/golden nest ring marking every Secret Hoard Den (zero shadows, low-poly cache).
pub fn build_hoard_den_node(
    parent: &mut Gd<Node3D>,
    local_pos: Vector3,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) {
    let mut den = Node3D::new_alloc();
    den.set_name("HoardDen");
    den.set_position(local_pos);

    add_cached_mesh(
        &mut den,
        "HoardRing",
        &mesh_cache.torus_12x6,
        Vector3::new(0.0, 0.18, 0.0),
        Vector3::new(2.64, 1.8, 2.64),
        Vector3::ZERO,
        &mats.hay_gold.clone().upcast(),
        false,
    );
    add_cached_mesh(
        &mut den,
        "HoardGlow",
        &mesh_cache.cyl_12,
        Vector3::new(0.0, 0.06, 0.0),
        Vector3::new(1.9, 0.08, 1.9),
        Vector3::ZERO,
        &mats.hoard_glow.clone().upcast(),
        false,
    );
    add_cached_mesh(
        &mut den,
        "HoardBeacon",
        &mesh_cache.particle_8x4,
        Vector3::new(0.0, 1.35, 0.0),
        Vector3::splat(0.56),
        Vector3::ZERO,
        &mats.gold.clone().upcast(),
        false,
    );

    parent.add_child(&den);
}

// === Standalone helpers retained for callers outside landmark batchers (e.g. gyms/silhouettes) ===

/// Solid static box with exact matching `BoxShape3D` collider.
pub fn add_static_box(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    size: Vector3,
    rot: Vector3,
    mat: &Gd<StandardMaterial3D>,
) -> Gd<StaticBody3D> {
    let mut body = StaticBody3D::new_alloc();
    body.set_name(name);
    body.set_position(pos);
    body.set_rotation(rot);

    let mut mi = MeshInstance3D::new_alloc();
    let mut mesh = BoxMesh::new_gd();
    mesh.set_size(size);
    mi.set_mesh(&mesh);
    mi.set_material_override(mat);
    body.add_child(&mi);

    let mut cs = CollisionShape3D::new_alloc();
    let mut shape = BoxShape3D::new_gd();
    shape.set_size(size);
    cs.set_shape(&shape);
    body.add_child(&cs);

    parent.add_child(&body);
    body
}

/// Visual-only box (for trims, railings, thin frames, distant silhouettes).
pub fn add_visual_box(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    size: Vector3,
    rot: Vector3,
    mat: &Gd<StandardMaterial3D>,
) -> Gd<MeshInstance3D> {
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name(name);
    let mut mesh = BoxMesh::new_gd();
    mesh.set_size(size);
    mi.set_mesh(&mesh);
    mi.set_material_override(mat);
    mi.set_position(pos);
    mi.set_rotation(rot);
    parent.add_child(&mi);
    mi
}

pub fn add_static_cylinder(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    radius_top: f32,
    radius_bot: f32,
    height: f32,
    mat: &Gd<StandardMaterial3D>,
) {
    let mut body = StaticBody3D::new_alloc();
    body.set_name(name);
    body.set_position(pos);

    let mut mi = MeshInstance3D::new_alloc();
    let mut mesh = CylinderMesh::new_gd();
    mesh.set_radial_segments(DEFAULT_CYL_SEGS as i32);
    mesh.set_top_radius(radius_top);
    mesh.set_bottom_radius(radius_bot);
    mesh.set_height(height);
    mi.set_mesh(&mesh);
    mi.set_material_override(mat);
    body.add_child(&mi);

    let mut cs = CollisionShape3D::new_alloc();
    let mut shape = CylinderShape3D::new_gd();
    shape.set_radius(radius_top.max(radius_bot));
    shape.set_height(height);
    cs.set_shape(&shape);
    body.add_child(&cs);

    parent.add_child(&body);
}

pub fn build_ramp(
    parent: &mut Gd<Node3D>,
    name: &str,
    bottom_pos: Vector3,
    top_pos: Vector3,
    width: f32,
    mat: &Gd<StandardMaterial3D>,
) {
    let diff = top_pos - bottom_pos;
    let horiz = (diff.x * diff.x + diff.z * diff.z).sqrt();
    let len = diff.length();
    let mid = (bottom_pos + top_pos) * 0.5;
    let yaw = diff.x.atan2(diff.z);
    let pitch = -(diff.y.atan2(horiz.max(0.01)));
    add_static_box(
        parent,
        name,
        mid,
        Vector3::new(width, 0.30, len),
        Vector3::new(pitch, yaw, 0.0),
        mat,
    );
}
