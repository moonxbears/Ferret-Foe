//! Canonical `MainHoardDen` placement invariants, sightline clearing reservations, static `0/4`
//! burrow baker, and dynamic `Stage_1..Stage_4` treehouse progression controller.
//!
//! Pure-Rust placement, clearing, and line-of-sight math are Godot-free and verified directly
//! against [`IslandMap`], [`LANDMARKS`], [`SECRET_SITES`], and [`SKYLINE_SPIRES`] under
//! `cargo test`. The thin Godot bridge (`bake_main_hoard_den_scene` / `MainHoardDenController`)
//! reuses `story_meshes`, `story_decals`, and the baked `HoardDen` catalogue asset with zero
//! `StandardMaterial3D::new_gd()` calls and panic-free FFI handling.

use crate::game::story::{ClueMarkVariant, ShinyKind};
use crate::world::baker::{ensure_asset_dir, save_resource};
use crate::world::builders::HoardDenInfo;
use crate::world::catalog::{
    CatalogAssetId, catalog_spec, instantiate_scene, save_packed_scene,
};
use crate::world::caves::SECRET_SITES;
use crate::world::districts::SKYLINE_SPIRES;
use crate::world::dressing::in_any_pond;
use crate::world::landmarks::{LANDMARKS, LandmarkId};
use crate::world::map::coastline::segment_dist;
use crate::world::map::{District, IslandMap, SKYLINE_SPIRE_PLINTH_EXTRA_M};
use crate::world::materials::{MaterialKey, MaterialPalette};
use crate::world::mesh_cache::MeshCache;
use crate::world::story_decals::attach_clue_sticker_node;
use crate::world::story_meshes::{
    build_hoard_burrow_baseline_buffer, build_hoard_stage_node, build_shiny_hero_visual,
};
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::{MeshInstance3D, Node, Node3D, PackedScene, ResourceLoader};
use godot::prelude::*;

/// Canonical world `(X, Z)` coordinates of `MainHoardDen` on the north Frontier–Rural seam (meters).
pub const MAIN_HOARD_DEN_XZ_M: [f32; 2] = [-900.0, -700.0];
/// Baked static `0/4` burrow scene path loaded at runtime when present.
pub const MAIN_HOARD_DEN_SCENE_PATH: &str = "res://scenes/world/main_hoard_den.tscn";
/// Externalized `.res` mesh path for the `0/4` burrow baseline cluster.
const MAIN_HOARD_DEN_BURROW_MESH_PATH: &str = "res://assets/world/meshes/main_hoard_den_burrow.res";
/// Root node name attached beneath `IslandWorld`.
pub const MAIN_HOARD_DEN_ROOT_NAME: &str = "MainHoardDen";
/// Circular clearing radius centered on `MAIN_HOARD_DEN_XZ_M` (meters).
pub const MAIN_HOARD_DEN_CLEARING_RADIUS_M: f32 = 28.0;
/// Half-width of the east sightline corridor toward `ObservationDome` (meters).
pub const MAIN_HOARD_DEN_LOS_HALF_W_M: f32 = 14.0;

const DEN_MIN_HEIGHT_M: f32 = 20.0;
const DEN_EYE_HEIGHT_OFFSET_M: f32 = 2.5;
const DOME_UPPER_TARGET_OFFSET_M: f32 = 18.0;
const PULLBACK_MIN_DX_M: f32 = -15.0;
const PULLBACK_MAX_DX_M: f32 = 8.0;
const PULLBACK_MIN_DZ_M: f32 = -8.0;
const PULLBACK_MAX_DZ_M: f32 = 15.0;
const ROAD_CLEAR_MIN_M: f32 = 12.0;
const RAIL_CLEAR_MIN_M: f32 = 12.0;
const RIVER_CLEAR_EXTRA_M: f32 = 12.0;
const POND_CLEAR_EXTRA_M: f32 = 10.0;
const LANDMARK_CLEAR_EXTRA_M: f32 = 10.0;
const SECRET_SITE_CLEAR_EXTRA_M: f32 = 10.0;
const SPIRE_LOS_CLEAR_EXTRA_M: f32 = 6.0;
const MAX_HOARD_STAGE: u8 = 4;
const BURROW_VIS_RANGE_M: f32 = 120.0;
const DEN_STICKER_SIZE_M: f32 = 0.34;
const DEN_STICKER_POS_M: [f32; 3] = [-0.42, 0.24, 0.62];
const DEN_STICKER_ROT_RAD: [f32; 3] = [-0.45, 0.35, -0.08];
const KEEPSAKE_STICKER_SIZE_M: f32 = 0.14;
const KEEPSAKE_SCALE: f32 = 0.78;
const LANTERN_HALO_RADIUS_SCALE: f32 = 0.56;
const LANTERN_HALO_PULSE_SPEED_RAD: f32 = 2.4;
const LANTERN_HALO_PULSE_AMP: f32 = 0.14;
const LANTERN_HALO_BOB_AMP_M: f32 = 0.03;
const STAGE4_TROPHY_POS_M: [f32; 3] = [0.0, 0.94, 0.56];

/// Pure-Rust check for the circular den clearing and SW/W camera pull-back pad around
/// [`MAIN_HOARD_DEN_XZ_M`].
#[inline]
pub fn in_main_hoard_den_pad(x: f32, z: f32) -> bool {
    let dx = x - MAIN_HOARD_DEN_XZ_M[0];
    let dz = z - MAIN_HOARD_DEN_XZ_M[1];
    if dx * dx + dz * dz < MAIN_HOARD_DEN_CLEARING_RADIUS_M * MAIN_HOARD_DEN_CLEARING_RADIUS_M {
        return true;
    }
    (PULLBACK_MIN_DX_M..=PULLBACK_MAX_DX_M).contains(&dx)
        && (PULLBACK_MIN_DZ_M..=PULLBACK_MAX_DZ_M).contains(&dz)
}

/// Reusable pure-Rust reservation covering the `MainHoardDen` clearing, SW/W camera pull-back pad,
/// and east sightline corridor toward `ObservationDome` (shared by `districts.rs` and
/// `dressing/spatial.rs`).
#[inline]
pub fn in_main_hoard_den_clearing(x: f32, z: f32) -> bool {
    if in_main_hoard_den_pad(x, z) {
        return true;
    }
    let dome = LandmarkId::ObservationDome.spec();
    segment_dist(MAIN_HOARD_DEN_XZ_M, [dome.x, dome.z], x, z) < MAIN_HOARD_DEN_LOS_HALF_W_M
}

/// Pure-Rust terrain LOS report from `(x, y + 2.5 m)` to `ObservationDome`'s upper dome.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LosCheckReport {
    pub origin_y_m: f32,
    pub dome_y_m: f32,
    pub min_terrain_clearance_m: f32,
    pub worst_t: f32,
    pub worst_xz_m: [f32; 2],
    pub worst_terrain_y_m: f32,
    pub worst_ray_y_m: f32,
    pub min_spire_clearance_m: f32,
    pub closest_spire_idx: usize,
}

/// Measure unobstructed terrain clearance and minimum `SKYLINE_SPIRES` footprint clearance along
/// the sightline from `(den_x, map.height + 2.5 m, den_z)` to `ObservationDome` upper dome.
pub fn evaluate_dome_los(map: &IslandMap, den_xz: [f32; 2]) -> LosCheckReport {
    let dome = LandmarkId::ObservationDome.spec();
    let origin_y_m = map.height(den_xz[0], den_xz[1]);
    let dome_y_m = map.height(dome.x, dome.z);
    let ray_y0 = origin_y_m + DEN_EYE_HEIGHT_OFFSET_M;
    let ray_y1 = dome_y_m + DOME_UPPER_TARGET_OFFSET_M;
    let dist_m = (dome.x - den_xz[0]).hypot(dome.z - den_xz[1]);
    let steps = (dist_m / 4.0).ceil().max(1.0) as usize;

    let mut min_terrain_clearance_m = f32::INFINITY;
    let mut worst_t = 0.0_f32;
    let mut worst_xz_m = den_xz;
    let mut worst_terrain_y_m = origin_y_m;
    let mut worst_ray_y_m = ray_y0;

    // Sample interior of ray (skipping immediate endpoints within 4 m of den/dome base).
    for i in 1..steps {
        let t = i as f32 / steps as f32;
        let px = den_xz[0] + (dome.x - den_xz[0]) * t;
        let pz = den_xz[1] + (dome.z - den_xz[1]) * t;
        let ray_y = ray_y0 + (ray_y1 - ray_y0) * t;
        let terr_y = map.height(px, pz);
        let clearance = ray_y - terr_y;
        if clearance < min_terrain_clearance_m {
            min_terrain_clearance_m = clearance;
            worst_t = t;
            worst_xz_m = [px, pz];
            worst_terrain_y_m = terr_y;
            worst_ray_y_m = ray_y;
        }
    }

    let mut min_spire_clearance_m = f32::INFINITY;
    let mut closest_spire_idx = 0_usize;
    for (idx, &(sx, sz, sw, _)) in SKYLINE_SPIRES.iter().enumerate() {
        let half_diag_m = ((sw + SKYLINE_SPIRE_PLINTH_EXTRA_M) * 0.5) * std::f32::consts::SQRT_2;
        let seg_d = segment_dist(den_xz, [dome.x, dome.z], sx, sz);
        let clearance = seg_d - (half_diag_m + SPIRE_LOS_CLEAR_EXTRA_M);
        if clearance < min_spire_clearance_m {
            min_spire_clearance_m = clearance;
            closest_spire_idx = idx;
        }
    }

    LosCheckReport {
        origin_y_m,
        dome_y_m,
        min_terrain_clearance_m,
        worst_t,
        worst_xz_m,
        worst_terrain_y_m,
        worst_ray_y_m,
        min_spire_clearance_m,
        closest_spire_idx,
    }
}

/// Pure-Rust validation checking every `MainHoardDen` placement invariant against `map`.
pub fn validate_main_hoard_den_site(map: &IslandMap, xz: [f32; 2]) -> Result<LosCheckReport, String> {
    let [x, z] = xz;
    if !map.is_land(x, z) {
        return Err(format!("({x:.1}, {z:.1}) is not land"));
    }
    let h = map.height(x, z);
    if h <= DEN_MIN_HEIGHT_M {
        return Err(format!("({x:.1}, {z:.1}) height {h:.2} m <= {DEN_MIN_HEIGHT_M:.1} m"));
    }
    let district = map.district_at(x, z);
    if district != District::Frontier {
        return Err(format!("({x:.1}, {z:.1}) in {district:?}, expected Frontier"));
    }
    let (road_clr, road_kind) = map.road_corridor.query_outer_clearance(x, z, ROAD_CLEAR_MIN_M + 2.0);
    if road_clr < ROAD_CLEAR_MIN_M {
        return Err(format!("({x:.1}, {z:.1}) road_clr={road_clr:.2} m ({road_kind:?}) < {ROAD_CLEAR_MIN_M:.1} m"));
    }
    let hwy_d = map.highway_dist(x, z);
    if hwy_d < ROAD_CLEAR_MIN_M {
        return Err(format!("({x:.1}, {z:.1}) hwy_dist={hwy_d:.2} m < {ROAD_CLEAR_MIN_M:.1} m"));
    }
    let sec_d = map.secondary_road_dist(x, z);
    if sec_d < ROAD_CLEAR_MIN_M {
        return Err(format!("({x:.1}, {z:.1}) sec_dist={sec_d:.2} m < {ROAD_CLEAR_MIN_M:.1} m"));
    }
    let cul_d = map.culdesac_dist(x, z);
    if cul_d < ROAD_CLEAR_MIN_M {
        return Err(format!("({x:.1}, {z:.1}) culdesac_dist={cul_d:.2} m < {ROAD_CLEAR_MIN_M:.1} m"));
    }
    let rail_d = map.rail_dist(x, z);
    if rail_d < RAIL_CLEAR_MIN_M {
        return Err(format!("({x:.1}, {z:.1}) rail_dist={rail_d:.2} m < {RAIL_CLEAR_MIN_M:.1} m"));
    }
    let (riv_d, riv_w, _) = map.river_dist(x, z);
    if riv_d < riv_w + RIVER_CLEAR_EXTRA_M {
        return Err(format!("({x:.1}, {z:.1}) river_dist={riv_d:.2} m < {:.2} m", riv_w + RIVER_CLEAR_EXTRA_M));
    }
    if in_any_pond(map, x, z, POND_CLEAR_EXTRA_M) {
        return Err(format!("({x:.1}, {z:.1}) inside pond clear margin"));
    }
    if map.near_bridge(x, z, ROAD_CLEAR_MIN_M) {
        return Err(format!("({x:.1}, {z:.1}) near bay bridge"));
    }
    if map.near_rail_station(x, z, RAIL_CLEAR_MIN_M) {
        return Err(format!("({x:.1}, {z:.1}) near rail station"));
    }
    if map.near_north_turnaround(x, z, ROAD_CLEAR_MIN_M) {
        return Err(format!("({x:.1}, {z:.1}) near north turnaround"));
    }
    for spec in LANDMARKS.iter() {
        let d = (x - spec.x).hypot(z - spec.z);
        let min_d = spec.flatten_radius + LANDMARK_CLEAR_EXTRA_M;
        if d < min_d {
            return Err(format!("({x:.1}, {z:.1}) near {:?}: {d:.1} < {min_d:.1} m", spec.id));
        }
    }
    for spec in SECRET_SITES.iter() {
        let d = (x - spec.x_m).hypot(z - spec.z_m);
        let min_d = spec.exterior_radius_m + SECRET_SITE_CLEAR_EXTRA_M;
        if d < min_d {
            return Err(format!("({x:.1}, {z:.1}) near {:?}: {d:.1} < {min_d:.1} m", spec.id));
        }
    }
    let mut dz = PULLBACK_MIN_DZ_M;
    while dz <= PULLBACK_MAX_DZ_M {
        let mut dx = PULLBACK_MIN_DX_M;
        while dx <= PULLBACK_MAX_DX_M {
            if !map.is_land(x + dx, z + dz) {
                return Err(format!(
                    "({x:.1}, {z:.1}) SW/W pull-back pad wet at ({:.1}, {:.1})",
                    x + dx,
                    z + dz
                ));
            }
            dx += 1.0;
        }
        dz += 1.0;
    }

    let los = evaluate_dome_los(map, xz);
    if los.min_terrain_clearance_m <= 0.0 {
        return Err(format!(
            "({x:.1}, {z:.1}) terrain blocks ObservationDome LOS at t={:.3} ({:.1}, {:.1}): terr={:.2} m >= ray={:.2} m (clearance={:.2} m)",
            los.worst_t,
            los.worst_xz_m[0],
            los.worst_xz_m[1],
            los.worst_terrain_y_m,
            los.worst_ray_y_m,
            los.min_terrain_clearance_m
        ));
    }
    if los.min_spire_clearance_m <= 0.0 {
        return Err(format!(
            "({x:.1}, {z:.1}) LOS clips SKYLINE_SPIRES[{}] (clearance={:.2} m)",
            los.closest_spire_idx, los.min_spire_clearance_m
        ));
    }
    Ok(los)
}

fn load_hoard_den_catalog_node() -> Result<Gd<Node3D>, String> {
    let scene_path = catalog_spec(CatalogAssetId::HoardDen).scene_path();
    let res = ResourceLoader::singleton()
        .load(&scene_path)
        .ok_or_else(|| format!("Missing catalogue asset '{scene_path}'"))?;
    let packed = res
        .try_cast::<PackedScene>()
        .map_err(|_| format!("Catalogue asset '{scene_path}' is not a PackedScene"))?;
    instantiate_scene(&packed, "HoardDen", Vector3::ZERO, Vector3::ZERO, Vector3::ONE)
}

fn attach_burrow_baseline_mesh(
    parent: &mut Gd<Node3D>,
    mats: &MaterialPalette,
    externalize_res: bool,
) -> Result<(), String> {
    let mut mesh = build_hoard_burrow_baseline_buffer().to_array_mesh();
    if externalize_res {
        ensure_asset_dir("res://assets/world/meshes")?;
        mesh = save_resource(&mut mesh, MAIN_HOARD_DEN_BURROW_MESH_PATH)?;
    }
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name("BurrowBaseline");
    mi.set_mesh(&mesh);
    mi.set_material_override(mats.material(MaterialKey::VertexColorLit));
    mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    mi.set_visibility_range_end(BURROW_VIS_RANGE_M);
    parent.add_child(&mi);
    Ok(())
}

/// Bake the static `0/4` `MainHoardDen` scene (`HoardDen` catalogue instance + `0/4` burrow
/// baseline cluster) to [`MAIN_HOARD_DEN_SCENE_PATH`].
pub fn bake_main_hoard_den_scene(
    map: &IslandMap,
    mats: &MaterialPalette,
    _mc: &MeshCache,
) -> Result<(), String> {
    let [x, z] = MAIN_HOARD_DEN_XZ_M;
    let mut root = Node3D::new_alloc();
    root.set_name(MAIN_HOARD_DEN_ROOT_NAME);
    root.set_position(Vector3::new(x, map.height(x, z), z));

    let res = (|| -> Result<(), String> {
        let den = load_hoard_den_catalog_node()?;
        root.add_child(&den);
        attach_burrow_baseline_mesh(&mut root, mats, true)?;
        save_packed_scene(&mut root, MAIN_HOARD_DEN_SCENE_PATH).map(|_| ())
    })();
    root.free();
    res
}

fn free_detached_node(mut node: Gd<Node3D>) {
    if !node.is_instance_valid() {
        return;
    }
    if let Some(mut parent) = node.get_parent() {
        parent.remove_child(&node);
    }
    node.queue_free();
}

fn disable_shadows_recursive(node: &mut Gd<Node>) {
    if let Ok(mut mi) = node.clone().try_cast::<MeshInstance3D>() {
        mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    }
    let count = node.get_child_count();
    for i in 0..count {
        if let Some(mut child) = node.get_child(i) {
            disable_shadows_recursive(&mut child);
        }
    }
}

fn attach_stage_keepsake(
    stage_node: &mut Gd<Node3D>,
    stage: u8,
    mats: &MaterialPalette,
    mc: &MeshCache,
    clue_mark: ClueMarkVariant,
) -> Result<Option<(Gd<MeshInstance3D>, f32)>, String> {
    let (shiny, pos, rot, sticker_offset) = match stage {
        1 => (
            ShinyKind::RustySoupLadle,
            Vector3::new(-0.04, 0.33, 0.16),
            Vector3::new(0.0, 0.42, -0.22),
            Vector3::new(0.08, 0.09, 0.10),
        ),
        2 => (
            ShinyKind::CrackedTeacup,
            Vector3::new(0.28, 0.28, 0.26),
            Vector3::new(0.0, -0.35, 0.0),
            Vector3::new(0.0, 0.12, 0.16),
        ),
        3 => (
            ShinyKind::OldPhoto,
            Vector3::new(0.0, 0.62, -0.44),
            Vector3::new(0.0, 0.0, 0.0),
            Vector3::new(0.16, 0.13, 0.05),
        ),
        4 => (
            ShinyKind::GlowingKidsTrophy,
            Vector3::new(STAGE4_TROPHY_POS_M[0], STAGE4_TROPHY_POS_M[1], STAGE4_TROPHY_POS_M[2]),
            Vector3::new(0.0, 0.0, 0.0),
            Vector3::new(0.15, -0.05, 0.16),
        ),
        _ => return Ok(None),
    };

    let mut hero = build_shiny_hero_visual(shiny, mats, mc);
    hero.set_position(pos);
    hero.set_rotation(rot);
    hero.set_scale(Vector3::splat(KEEPSAKE_SCALE));
    let mut hero_base = hero.clone().upcast::<Node>();
    disable_shadows_recursive(&mut hero_base);
    stage_node.add_child(&hero);

    attach_clue_sticker_node(
        stage_node,
        &format!("StageKeepsakeSticker_{stage}"),
        clue_mark,
        Color::from_rgb(1.0, 0.94, 0.72),
        pos + sticker_offset,
        Vector3::new(0.0, 0.0, 0.08),
        KEEPSAKE_STICKER_SIZE_M,
    )?;

    if stage == 4 {
        let mut halo = MeshInstance3D::new_alloc();
        halo.set_name("LanternHalo");
        halo.set_mesh(&mc.sphere_12x6);
        halo.set_material_override(mats.material(MaterialKey::HoardGlow));
        let halo_y = pos.y + 0.18;
        halo.set_position(Vector3::new(pos.x, halo_y, pos.z));
        halo.set_scale(Vector3::splat(LANTERN_HALO_RADIUS_SCALE));
        halo.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        halo.set_visibility_range_end(BURROW_VIS_RANGE_M);
        stage_node.add_child(&halo);
        return Ok(Some((halo, halo_y)));
    }
    Ok(None)
}

/// Runtime controller owning the mounted `MainHoardDen` (`0/4` burrow + dynamic `Stage_1..Stage_4`
/// treehouse scrap nodes, keepsake Shinies, warm lantern halo, and clue sticker decal).
pub struct MainHoardDenController {
    root: Option<Gd<Node3D>>,
    stage_nodes: [Option<Gd<Node3D>>; 4],
    lantern_halo: Option<Gd<MeshInstance3D>>,
    lantern_base_y: f32,
    lantern_phase_rad: f32,
    world_pos: Vector3,
    current_stage: u8,
}

impl Default for MainHoardDenController {
    fn default() -> Self {
        Self::new()
    }
}

impl MainHoardDenController {
    /// Construct an unmounted controller handle.
    pub const fn new() -> Self {
        Self {
            root: None,
            stage_nodes: [None, None, None, None],
            lantern_halo: None,
            lantern_base_y: 0.0,
            lantern_phase_rad: 0.0,
            world_pos: Vector3::ZERO,
            current_stage: 0,
        }
    }

    /// Mount `MainHoardDen` under `root`, loading [`MAIN_HOARD_DEN_SCENE_PATH`] when baked or
    /// constructing the `0/4` baseline directly with a warning so pre-bake tests still run cleanly.
    pub fn mount(
        root: &mut Gd<Node3D>,
        map: &IslandMap,
        mats: &MaterialPalette,
        mc: &MeshCache,
        clue_mark: ClueMarkVariant,
        initial_stage: u8,
    ) -> Result<Self, String> {
        let [x, z] = MAIN_HOARD_DEN_XZ_M;
        let world_pos = Vector3::new(x, map.height(x, z), z);
        let mut den_root = load_or_build_baseline(mats, world_pos);

        let setup_res = (|| -> Result<([Option<Gd<Node3D>>; 4], Option<(Gd<MeshInstance3D>, f32)>), String> {
            let mut stage_nodes: [Option<Gd<Node3D>>; 4] = [None, None, None, None];
            let mut lantern = None;
            for stage in 1..=MAX_HOARD_STAGE {
                let mut node = build_hoard_stage_node(stage, mats);
                node.set_name(&format!("Stage_{stage}"));
                node.set_visible(stage <= initial_stage.min(MAX_HOARD_STAGE));
                if let Some(halo_info) = attach_stage_keepsake(&mut node, stage, mats, mc, clue_mark)? {
                    lantern = Some(halo_info);
                }
                den_root.add_child(&node);
                stage_nodes[(stage - 1) as usize] = Some(node);
            }
            attach_clue_sticker_node(
                &mut den_root,
                "ClueSticker",
                clue_mark,
                Color::from_rgb(1.0, 0.94, 0.72),
                Vector3::new(DEN_STICKER_POS_M[0], DEN_STICKER_POS_M[1], DEN_STICKER_POS_M[2]),
                Vector3::new(DEN_STICKER_ROT_RAD[0], DEN_STICKER_ROT_RAD[1], DEN_STICKER_ROT_RAD[2]),
                DEN_STICKER_SIZE_M,
            )?;
            Ok((stage_nodes, lantern))
        })();

        let (stage_nodes, lantern) = match setup_res {
            Ok(data) => data,
            Err(err) => {
                den_root.free();
                return Err(err);
            }
        };

        let (lantern_halo, lantern_base_y) = match lantern {
            Some((h, by)) => (Some(h), by),
            None => (None, 0.0),
        };

        root.add_child(&den_root.clone().upcast::<Node>());
        let clamped_stage = initial_stage.min(MAX_HOARD_STAGE);
        Ok(Self {
            root: Some(den_root),
            stage_nodes,
            lantern_halo,
            lantern_base_y,
            lantern_phase_rad: 0.0,
            world_pos,
            current_stage: clamped_stage,
        })
    }

    /// Gently pulse and bob the `Stage_4` trophy lantern halo when `current_stage >= 4` (zero allocs).
    pub fn step(&mut self, dt_secs: f32) {
        if self.current_stage < MAX_HOARD_STAGE || !dt_secs.is_finite() || dt_secs <= 0.0 {
            return;
        }
        let Some(halo) = self.lantern_halo.as_mut() else {
            return;
        };
        if !halo.is_instance_valid() {
            return;
        }
        self.lantern_phase_rad =
            (self.lantern_phase_rad + dt_secs * LANTERN_HALO_PULSE_SPEED_RAD).rem_euclid(std::f32::consts::TAU);
        let scale = LANTERN_HALO_RADIUS_SCALE * (1.0 + LANTERN_HALO_PULSE_AMP * self.lantern_phase_rad.sin());
        let bob_y = self.lantern_base_y + LANTERN_HALO_BOB_AMP_M * self.lantern_phase_rad.cos();
        let mut pos = halo.get_position();
        pos.y = bob_y;
        halo.set_position(pos);
        halo.set_scale(Vector3::splat(scale));
    }

    /// Update treehouse scrap stage visibility (`Stage_1..=Stage_k` visible iff `k <= stage`).
    pub fn set_stage(&mut self, stage: u8) {
        let clamped = stage.min(MAX_HOARD_STAGE);
        self.current_stage = clamped;
        for (idx, slot) in self.stage_nodes.iter_mut().enumerate() {
            let stage_num = (idx + 1) as u8;
            if let Some(node) = slot.as_mut()
                && node.is_instance_valid()
            {
                node.set_visible(stage_num <= clamped);
            }
        }
    }

    /// Currently active treehouse progression stage (`0..=4`).
    pub const fn stage(&self) -> u8 {
        self.current_stage
    }

    /// True when the requested stage node (`0` baseline, `1..=4` scrap clusters) is mounted and visible.
    pub fn is_stage_visible(&self, stage: u8) -> bool {
        if !self.is_mounted() {
            return false;
        }
        if stage == 0 {
            return true;
        }
        let Some(slot) = self.stage_nodes.get((stage - 1) as usize) else {
            return false;
        };
        slot.as_ref()
            .is_some_and(|node| node.is_instance_valid() && node.is_visible())
    }

    /// World-space base position of `MainHoardDen`.
    pub const fn world_pos(&self) -> Vector3 {
        self.world_pos
    }

    /// `HoardDenInfo` descriptor allowing Shinies to be delivered to `MainHoardDen`.
    pub fn hoard_den_info(&self) -> HoardDenInfo {
        HoardDenInfo {
            landmark: LandmarkId::FireLookout,
            pos: self.world_pos,
        }
    }

    /// True while the `MainHoardDen` root node is alive.
    pub fn is_mounted(&self) -> bool {
        self.root.as_ref().is_some_and(Gd::is_instance_valid)
    }

    /// Write current treehouse stage (`0..=4`) into a decoupled world-story sync snapshot.
    pub fn export_sync_state(
        &self,
        out: &mut crate::world::story_overlay::WorldStorySyncSnapshot,
    ) {
        out.hoard_den_stage = self.current_stage;
    }

    /// Mirror Host-authoritative treehouse stage (`0..=4`) from a decoupled world-story sync snapshot.
    pub fn apply_sync_state(
        &mut self,
        snap: &crate::world::story_overlay::WorldStorySyncSnapshot,
    ) {
        self.set_stage(snap.hoard_den_stage);
    }

    /// Detach and release `MainHoardDen` and all dynamic stage children (`0` orphans).
    pub fn shutdown(&mut self) {
        self.lantern_halo = None;
        self.lantern_base_y = 0.0;
        self.lantern_phase_rad = 0.0;
        for slot in &mut self.stage_nodes {
            *slot = None;
        }
        if let Some(node) = self.root.take() {
            free_detached_node(node);
        }
        self.current_stage = 0;
    }
}

fn load_or_build_baseline(mats: &MaterialPalette, world_pos: Vector3) -> Gd<Node3D> {
    let mut loader = ResourceLoader::singleton();
    if loader.exists(MAIN_HOARD_DEN_SCENE_PATH)
        && let Some(res) = loader.load(MAIN_HOARD_DEN_SCENE_PATH)
        && let Ok(packed) = res.try_cast::<PackedScene>()
        && let Some(inst) = packed.instantiate()
        && let Ok(mut n3d) = inst.try_cast::<Node3D>()
    {
        n3d.set_name(MAIN_HOARD_DEN_ROOT_NAME);
        n3d.set_position(world_pos);
        return n3d;
    }

    godot_warn!(
        "MainHoardDen baked scene '{}' unavailable; building 0/4 burrow baseline directly",
        MAIN_HOARD_DEN_SCENE_PATH
    );
    let mut fallback = Node3D::new_alloc();
    fallback.set_name(MAIN_HOARD_DEN_ROOT_NAME);
    fallback.set_position(world_pos);
    match load_hoard_den_catalog_node() {
        Ok(den) => fallback.add_child(&den),
        Err(err) => godot_warn!("MainHoardDen missing HoardDen catalog fallback: {err}"),
    }
    if let Err(err) = attach_burrow_baseline_mesh(&mut fallback, mats, false) {
        godot_error!("MainHoardDen failed to build 0/4 baseline mesh: {err}");
    }
    fallback
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn main_hoard_den_placement_clearance_and_dome_los_pass() {
        let map = IslandMap::new();
        let los = validate_main_hoard_den_site(&map, MAIN_HOARD_DEN_XZ_M)
            .expect("MAIN_HOARD_DEN_XZ_M must satisfy all placement, clearance, and LOS invariants");
        assert!(los.origin_y_m > DEN_MIN_HEIGHT_M);
        assert!(los.min_terrain_clearance_m > 0.0);
        assert!(los.min_spire_clearance_m > 0.0);
        let [dx, dz] = MAIN_HOARD_DEN_XZ_M;
        let h = map.height(dx, dz);
        let (road_clr, road_kind) = map.road_corridor.query_outer_clearance(dx, dz, 30.0);
        let rail_d = map.rail_dist(dx, dz);
        let (riv_d, riv_w, _) = map.river_dist(dx, dz);
        eprintln!(
            "MainHoardDen={MAIN_HOARD_DEN_XZ_M:?} district={:?} h={h:.2}m road_clr={road_clr:.2}m({road_kind:?}) rail={rail_d:.2}m riv={riv_d:.2}/{riv_w:.1}m dome_y={:.2}m min_los_clr={:.2}m (t={:.3} xz={:?} terr={:.2} ray={:.2}) min_spire_clr={:.2}m (spire={})",
            map.district_at(dx, dz),
            los.dome_y_m,
            los.min_terrain_clearance_m,
            los.worst_t,
            los.worst_xz_m,
            los.worst_terrain_y_m,
            los.worst_ray_y_m,
            los.min_spire_clearance_m,
            los.closest_spire_idx
        );
    }

    #[test]
    fn main_hoard_den_clearing_covers_center_pullback_and_east_wedge() {
        let [dx, dz] = MAIN_HOARD_DEN_XZ_M;
        let dome = LandmarkId::ObservationDome.spec();
        assert!(in_main_hoard_den_pad(dx, dz));
        assert!(in_main_hoard_den_pad(dx + PULLBACK_MIN_DX_M, dz + PULLBACK_MAX_DZ_M));
        assert!(in_main_hoard_den_pad(dx + PULLBACK_MAX_DX_M, dz + PULLBACK_MIN_DZ_M));
        let mid_x = (dx + dome.x) * 0.5;
        let mid_z = (dz + dome.z) * 0.5;
        assert!(in_main_hoard_den_clearing(mid_x, mid_z));
        assert!(!in_main_hoard_den_clearing(dx, dz + 200.0));
        assert!(!in_main_hoard_den_pad(mid_x, mid_z));
    }
}
