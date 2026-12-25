//! Sunlit atmosphere, ocean clipmap, batched bay bridges, distant silhouettes,
//! and asynchronous off-thread terrain/landmark streaming (GDExtension bridge).

use crate::world::builders::LandmarkBuildOutput;
use crate::world::island_map::{
    BridgeSpec, IslandMap, SEA_LEVEL, WORLD_D, WORLD_HALF_D, WORLD_HALF_W, WORLD_W,
};
use crate::world::landmarks::{LANDMARKS, LandmarkId};
use crate::world::materials::{MaterialKey, MaterialPalette};
use crate::world::mesh_batch::StaticMeshBatcher;
use crate::world::mesh_cache::MeshCache;
use crate::world::terrain_chunk::{
    ChunkBuildData, build_terrain_chunk_data, build_terrain_mesh_data, commit_terrain_chunk,
    upload_terrain_mesh, world_to_chunk,
};
use godot::classes::directional_light_3d::ShadowMode;
use godot::classes::environment::{AmbientSource, BgMode, ToneMapper};
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::light_3d::Param as LightParam;
use godot::classes::{
    DirectionalLight3D, Environment, Material, MeshInstance3D, Node3D, PlaneMesh, Sky,
    WorldEnvironment,
};
use godot::global::godot_error;
use godot::prelude::*;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread::{self, JoinHandle};

const CHUNK_LOAD_RADIUS: i32 = 2; // 5x5 chunks = 800m x 800m high-res area
const CHUNK_DROP_RADIUS: i32 = 3;
const MAX_CHUNK_COMMITS_PER_FRAME: usize = 1;
const LANDMARK_ACTIVE_RADIUS_SYNC_M: f32 = 540.0;
const LANDMARK_ACTIVE_RADIUS_PLAY_M: f32 = 480.0;
const LANDMARK_DROP_RADIUS_M: f32 = 640.0;
const OCEAN_INNER_SIZE_M: f32 = 1200.0;
const OCEAN_INNER_SUBDIV: i32 = 47; // 48 quads => exact 25.0 m spacing
const OCEAN_INNER_SNAP_M: f32 = OCEAN_INNER_SIZE_M / (OCEAN_INNER_SUBDIV + 1) as f32;
const OCEAN_OUTER_HALF_W_M: f32 = 5000.0;
const OCEAN_OUTER_HALF_D_M: f32 = 4000.0;
const OCEAN_SKIRT_SUBDIV_LONG: i32 = 11;
const OCEAN_SKIRT_SUBDIV_SHORT: i32 = 5;
const SHADOW_MAX_DISTANCE_M: f32 = 150.0;
const FOG_DENSITY: f32 = 0.00012;

/// Delta of streamed hero landmarks activated or deactivated during `WorldStreamer::update`.
pub struct StreamEvent {
    pub activated: Vec<LandmarkBuildOutput>,
    pub deactivated: Vec<LandmarkId>,
}

struct ChunkWorker {
    req_tx: Option<Sender<(i32, i32)>>,
    res_rx: Receiver<ChunkBuildData>,
    handle: Option<JoinHandle<()>>,
}

/// Manages atmosphere, ocean clipmap, permanent bridges, distant silhouettes, and async chunk streaming.
pub struct WorldStreamer {
    pub terrain_root: Gd<Node3D>,
    pub landmark_root: Gd<Node3D>,
    pub silhouette_root: Gd<Node3D>,
    map: Arc<IslandMap>,
    ocean_root: Gd<Node3D>,
    loaded_chunks: HashMap<(i32, i32), Gd<Node3D>>,
    in_flight_chunks: HashSet<(i32, i32)>,
    pending_commits: VecDeque<ChunkBuildData>,
    pending_commit_keys: HashSet<(i32, i32)>,
    loaded_landmarks: HashMap<LandmarkId, Gd<Node3D>>,
    silhouettes: HashMap<LandmarkId, Gd<Node3D>>,
    worker: Option<ChunkWorker>,
    drop_keys_scratch: Vec<(i32, i32)>,
    request_keys_scratch: Vec<(i32, i32)>,
    last_ocean_snap: Option<(i32, i32)>,
    pub last_center_chunk: Option<(i32, i32)>,
}

impl WorldStreamer {
    /// Construct world environment, ocean clipmap, distant base, batched bridges, silhouettes,
    /// and spawn the background terrain chunk worker thread.
    pub fn new(
        parent: &mut Gd<Node3D>,
        map: Arc<IslandMap>,
        mats: &MaterialPalette,
        mesh_cache: &MeshCache,
    ) -> Self {
        Self::build_atmosphere(parent, mats);
        let ocean_root = Self::build_global_ocean(parent, mats);
        Self::build_distant_terrain_base(parent, &map, mats);
        Self::build_permanent_bridges(parent, &map, mats);

        let mut silhouette_root = Node3D::new_alloc();
        silhouette_root.set_name("DistantSilhouettes");
        let silhouettes = Self::build_distant_silhouettes(&mut silhouette_root, &map, mats, mesh_cache);
        parent.add_child(&silhouette_root);

        let mut terrain_root = Node3D::new_alloc();
        terrain_root.set_name("TerrainChunks");
        parent.add_child(&terrain_root);

        let mut landmark_root = Node3D::new_alloc();
        landmark_root.set_name("ActiveLandmarks");
        parent.add_child(&landmark_root);

        let worker = Self::spawn_chunk_worker(Arc::clone(&map));

        Self {
            terrain_root,
            landmark_root,
            silhouette_root,
            map,
            ocean_root,
            loaded_chunks: HashMap::new(),
            in_flight_chunks: HashSet::new(),
            pending_commits: VecDeque::new(),
            pending_commit_keys: HashSet::new(),
            loaded_landmarks: HashMap::new(),
            silhouettes,
            worker,
            drop_keys_scratch: Vec::with_capacity(32),
            request_keys_scratch: Vec::with_capacity(32),
            last_ocean_snap: None,
            last_center_chunk: None,
        }
    }

    fn spawn_chunk_worker(map: Arc<IslandMap>) -> Option<ChunkWorker> {
        let (req_tx, req_rx) = mpsc::channel::<(i32, i32)>();
        let (res_tx, res_rx) = mpsc::channel::<ChunkBuildData>();
        let spawned = thread::Builder::new()
            .name("chunk-worker".to_string())
            .spawn(move || {
                while let Ok((cx, cz)) = req_rx.recv() {
                    let data = build_terrain_chunk_data(&map, cx, cz);
                    if res_tx.send(data).is_err() {
                        break;
                    }
                }
            });
        match spawned {
            Ok(handle) => Some(ChunkWorker {
                req_tx: Some(req_tx),
                res_rx,
                handle: Some(handle),
            }),
            Err(err) => {
                godot_error!("Failed to spawn chunk-worker thread: {err}; falling back to sync builds");
                None
            }
        }
    }

    fn build_atmosphere(parent: &mut Gd<Node3D>, mats: &MaterialPalette) {
        let mut sky = Sky::new_gd();
        sky.set_material(&mats.sky_shader_mat);

        let mut env = Environment::new_gd();
        env.set_background(BgMode::SKY);
        env.set_sky(&sky);
        env.set_tonemapper(ToneMapper::AGX);
        env.set_ambient_source(AmbientSource::SKY);
        env.set_ambient_light_color(Color::from_rgb(0.95, 0.88, 0.74));
        env.set_ambient_light_energy(0.28);
        env.set_ambient_light_sky_contribution(0.35);
        env.set_ssao_enabled(true);
        env.set_ssao_radius(1.2);
        env.set_ssao_intensity(1.4);
        env.set_glow_enabled(true);
        env.set_glow_intensity(0.35);
        env.set_glow_bloom(0.08);
        env.set_glow_hdr_bleed_threshold(1.15);
        env.set_fog_enabled(true);
        env.set_fog_light_color(Color::from_rgb(0.86, 0.90, 0.94));
        env.set_fog_density(FOG_DENSITY);
        env.set_fog_sky_affect(0.08);

        let mut we = WorldEnvironment::new_alloc();
        we.set_name("WorldEnvironment");
        we.set_environment(&env);
        parent.add_child(&we);

        let mut sun = DirectionalLight3D::new_alloc();
        sun.set_name("SunLight");
        sun.set_rotation(Vector3::new(-0.54, 0.68, 0.0));
        sun.set_color(Color::from_rgb(1.0, 0.93, 0.80));
        sun.set_param(LightParam::ENERGY, 1.32);
        sun.set_shadow(true);
        sun.set_param(LightParam::SHADOW_MAX_DISTANCE, SHADOW_MAX_DISTANCE_M);
        sun.set_shadow_mode(ShadowMode::PARALLEL_2_SPLITS);
        parent.add_child(&sun);
    }

    fn build_ocean_strip(
        parent: &mut Gd<Node3D>,
        name: &str,
        size: Vector2,
        subdiv_w: i32,
        subdiv_d: i32,
        pos: Vector3,
        mats: &MaterialPalette,
    ) {
        let mut mi = MeshInstance3D::new_alloc();
        mi.set_name(name);
        let mut plane = PlaneMesh::new_gd();
        plane.set_size(size);
        plane.set_subdivide_width(subdiv_w);
        plane.set_subdivide_depth(subdiv_d);
        mi.set_mesh(&plane);
        mi.set_material_override(&mats.water_ocean);
        mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        mi.set_position(pos);
        parent.add_child(&mi);
    }

    /// Build a zero-overlap ocean clipmap: dense 1,200x1,200 m inner grid framed by 4 outer skirts.
    fn build_global_ocean(parent: &mut Gd<Node3D>, mats: &MaterialPalette) -> Gd<Node3D> {
        let mut ocean_root = Node3D::new_alloc();
        ocean_root.set_name("GlobalOcean");

        let inner_half = OCEAN_INNER_SIZE_M * 0.5;
        let ns_depth = OCEAN_OUTER_HALF_D_M - inner_half;
        let ew_width = OCEAN_OUTER_HALF_W_M - inner_half;
        let full_width = OCEAN_OUTER_HALF_W_M * 2.0;

        Self::build_ocean_strip(
            &mut ocean_root,
            "GlobalOceanInner",
            Vector2::new(OCEAN_INNER_SIZE_M, OCEAN_INNER_SIZE_M),
            OCEAN_INNER_SUBDIV,
            OCEAN_INNER_SUBDIV,
            Vector3::ZERO,
            mats,
        );
        Self::build_ocean_strip(
            &mut ocean_root,
            "GlobalOceanNorth",
            Vector2::new(full_width, ns_depth),
            OCEAN_SKIRT_SUBDIV_LONG,
            OCEAN_SKIRT_SUBDIV_SHORT,
            Vector3::new(0.0, 0.0, -(inner_half + ns_depth * 0.5)),
            mats,
        );
        Self::build_ocean_strip(
            &mut ocean_root,
            "GlobalOceanSouth",
            Vector2::new(full_width, ns_depth),
            OCEAN_SKIRT_SUBDIV_LONG,
            OCEAN_SKIRT_SUBDIV_SHORT,
            Vector3::new(0.0, 0.0, inner_half + ns_depth * 0.5),
            mats,
        );
        Self::build_ocean_strip(
            &mut ocean_root,
            "GlobalOceanWest",
            Vector2::new(ew_width, OCEAN_INNER_SIZE_M),
            OCEAN_SKIRT_SUBDIV_SHORT,
            OCEAN_SKIRT_SUBDIV_SHORT,
            Vector3::new(-(inner_half + ew_width * 0.5), 0.0, 0.0),
            mats,
        );
        Self::build_ocean_strip(
            &mut ocean_root,
            "GlobalOceanEast",
            Vector2::new(ew_width, OCEAN_INNER_SIZE_M),
            OCEAN_SKIRT_SUBDIV_SHORT,
            OCEAN_SKIRT_SUBDIV_SHORT,
            Vector3::new(inner_half + ew_width * 0.5, 0.0, 0.0),
            mats,
        );

        parent.add_child(&ocean_root);
        ocean_root
    }

    fn build_distant_terrain_base(
        parent: &mut Gd<Node3D>,
        map: &IslandMap,
        mats: &MaterialPalette,
    ) {
        let mesh_data = build_terrain_mesh_data(
            map,
            -WORLD_HALF_W,
            -WORLD_HALF_D,
            WORLD_W,
            WORLD_D,
            100,
            56,
            -0.45, // Slightly recessed below high-res chunks to avoid z-fighting
        );
        let mesh = upload_terrain_mesh(&mesh_data);
        let mut base = MeshInstance3D::new_alloc();
        base.set_name("DistantIslandBase");
        base.set_mesh(&mesh);
        base.set_material_override(&mats.terrain);
        base.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        parent.add_child(&base);
    }

    fn build_permanent_bridges(
        parent: &mut Gd<Node3D>,
        map: &IslandMap,
        mats: &MaterialPalette,
    ) {
        let mut root = Node3D::new_alloc();
        root.set_name("BayBridges");

        for b in &map.bridges {
            Self::build_single_bridge(&mut root, map, b, mats);
        }

        parent.add_child(&root);
    }

    fn build_single_bridge(
        parent: &mut Gd<Node3D>,
        map: &IslandMap,
        spec: &BridgeSpec,
        mats: &MaterialPalette,
    ) {
        let mut b_node = Node3D::new_alloc();
        b_node.set_name(spec.name);
        let mut batcher = StaticMeshBatcher::new();

        let segs = 12usize;
        let sx = spec.start[0];
        let sz = spec.start[1];
        let ex = spec.end[0];
        let ez = spec.end[1];
        let start_ground = map.height(sx, sz).max(2.0);
        let end_ground = map.height(ex, ez).max(2.0);
        let asphalt_slot = MaterialKey::Asphalt as usize;
        let stone_dark_slot = MaterialKey::StoneDark as usize;
        let bridge_red_slot = MaterialKey::BridgeRed as usize;
        let steel_slot = MaterialKey::Steel as usize;
        let rail_slot = if spec.has_suspension_towers {
            bridge_red_slot
        } else {
            MaterialKey::Stone as usize
        };

        for i in 0..segs {
            let t0 = i as f32 / segs as f32;
            let t1 = (i + 1) as f32 / segs as f32;
            let tm = (t0 + t1) * 0.5;
            let x0 = sx + (ex - sx) * t0;
            let z0 = sz + (ez - sz) * t0;
            let x1 = sx + (ex - sx) * t1;
            let z1 = sz + (ez - sz) * t1;

            let y0 = IslandMap::bridge_deck_y(spec, t0);
            let y1 = IslandMap::bridge_deck_y(spec, t1);
            let ym = (y0 + y1) * 0.5;
            let len = ((x1 - x0).powi(2) + (z1 - z0).powi(2)).sqrt() + 0.6;
            let yaw = (x1 - x0).atan2(z1 - z0);
            let pitch = -((y1 - y0).atan2(len.max(0.1)));
            let w = spec.half_width * 2.0;

            batcher.add_box(
                [(x0 + x1) * 0.5, ym, (z0 + z1) * 0.5],
                [w, 0.9, len],
                [pitch, yaw, 0.0],
                asphalt_slot,
                true,
                true,
            );
            // Thin side railings: keep collision, disable shadow casting
            let rx = (yaw + std::f32::consts::FRAC_PI_2).sin() * (spec.half_width - 0.35);
            let rz = (yaw + std::f32::consts::FRAC_PI_2).cos() * (spec.half_width - 0.35);
            for side in [-1.0_f32, 1.0_f32] {
                batcher.add_box(
                    [
                        (x0 + x1) * 0.5 + rx * side,
                        ym + 1.1,
                        (z0 + z1) * 0.5 + rz * side,
                    ],
                    [0.55, 1.4, len],
                    [pitch, yaw, 0.0],
                    rail_slot,
                    false,
                    true,
                );
            }
            if i == 3 || i == 6 || i == 9 {
                let px = sx + (ex - sx) * tm;
                let pz = sz + (ez - sz) * tm;
                let pier_h = ym + 8.0;
                batcher.add_box(
                    [px, ym - pier_h * 0.5, pz],
                    [w * 0.85, pier_h, 4.2],
                    [0.0, yaw, 0.0],
                    stone_dark_slot,
                    true,
                    true,
                );
            }
        }

        // Approach ramps tying both ends cleanly down to shore terrain.
        let dir_x = ex - sx;
        let dir_z = ez - sz;
        let len_full = (dir_x * dir_x + dir_z * dir_z).sqrt().max(1.0);
        let ux = dir_x / len_full;
        let uz = dir_z / len_full;
        let ramp_len = 36.0;
        batcher.add_ramp(
            [sx - ux * ramp_len, start_ground - 0.1, sz - uz * ramp_len],
            [sx, spec.deck_height, sz],
            spec.half_width * 2.0,
            0.9,
            asphalt_slot,
            true,
        );
        batcher.add_ramp(
            [ex + ux * ramp_len, end_ground - 0.1, ez + uz * ramp_len],
            [ex, spec.deck_height, ez],
            spec.half_width * 2.0,
            0.9,
            asphalt_slot,
            true,
        );

        if spec.has_suspension_towers {
            let yaw = dir_x.atan2(dir_z);
            let rx = (yaw + std::f32::consts::FRAC_PI_2).sin();
            let rz = (yaw + std::f32::consts::FRAC_PI_2).cos();
            let tower_h = 68.0;
            for t in [0.28_f32, 0.72_f32] {
                let tx = sx + dir_x * t;
                let tz = sz + dir_z * t;
                let deck_y = IslandMap::bridge_deck_y(spec, t);
                for side in [-1.0_f32, 1.0_f32] {
                    batcher.add_box(
                        [
                            tx + rx * side * spec.half_width,
                            deck_y + tower_h * 0.5 - 10.0,
                            tz + rz * side * spec.half_width,
                        ],
                        [3.6, tower_h + 20.0, 4.2],
                        [0.0, yaw, 0.0],
                        bridge_red_slot,
                        true,
                        true,
                    );
                }
                for by in [22.0_f32, 42.0_f32, 56.0_f32] {
                    batcher.add_box(
                        [tx, deck_y + by, tz],
                        [spec.half_width * 2.1, 3.0, 2.8],
                        [0.0, yaw, 0.0],
                        bridge_red_slot,
                        false,
                        false,
                    );
                }
            }
            let cable_segs = 18usize;
            for side in [-1.0_f32, 1.0_f32] {
                for i in 0..cable_segs {
                    let s0 = i as f32 / cable_segs as f32;
                    let s1 = (i + 1) as f32 / cable_segs as f32;
                    let cy = |s: f32| {
                        let d_from_t1 = ((s - 0.28) / 0.28).abs();
                        let d_from_t2 = ((s - 0.72) / 0.28).abs();
                        let base = IslandMap::bridge_deck_y(spec, s);
                        if s < 0.28 {
                            base + 54.0 * (1.0 - d_from_t1).powf(1.4) + 3.0
                        } else if s > 0.72 {
                            base + 54.0 * (1.0 - d_from_t2).powf(1.4) + 3.0
                        } else {
                            let u = (s - 0.5) / 0.22;
                            base + 14.0 + u * u * 42.0
                        }
                    };
                    let p0 = Vector3::new(
                        sx + dir_x * s0 + rx * side * spec.half_width,
                        cy(s0),
                        sz + dir_z * s0 + rz * side * spec.half_width,
                    );
                    let p1 = Vector3::new(
                        sx + dir_x * s1 + rx * side * spec.half_width,
                        cy(s1),
                        sz + dir_z * s1 + rz * side * spec.half_width,
                    );
                    let mid = (p0 + p1) * 0.5;
                    let diff = p1 - p0;
                    let clen = diff.length();
                    let cpitch = -(diff.y.atan2((diff.x * diff.x + diff.z * diff.z).sqrt().max(0.01)));
                    batcher.add_box(
                        [mid.x, mid.y, mid.z],
                        [0.85, 0.85, clen + 0.3],
                        [cpitch, yaw, 0.0],
                        steel_slot,
                        false,
                        false,
                    );
                }
            }
        }

        batcher.flush_to_godot(&mut b_node, "Bridge", |slot| {
            mats.material_by_slot(slot)
                .map(|m| m.clone().upcast::<Material>())
        });
        parent.add_child(&b_node);
    }

    fn build_distant_silhouettes(
        root: &mut Gd<Node3D>,
        map: &IslandMap,
        mats: &MaterialPalette,
        mesh_cache: &MeshCache,
    ) -> HashMap<LandmarkId, Gd<Node3D>> {
        let mut out = HashMap::new();

        // Always-visible Megalopolis skyline backdrop cluster (zero shadow casting)
        let skyline_pts: &[(f32, f32, f32, f32)] = &[
            (1520.0, -320.0, 28.0, 128.0),
            (1590.0, -240.0, 32.0, 156.0),
            (1640.0, -380.0, 26.0, 118.0),
            (1500.0, -140.0, 30.0, 142.0),
            (1600.0, -40.0, 24.0, 168.0),
            (1660.0, 90.0, 28.0, 122.0),
            (1540.0, 160.0, 26.0, 108.0),
            (1690.0, -190.0, 24.0, 134.0),
            (1570.0, -460.0, 24.0, 96.0),
        ];
        for (i, &(x, z, w, h)) in skyline_pts.iter().enumerate() {
            let gy = map.height(x, z).max(4.0);
            let mut tower = MeshInstance3D::new_alloc();
            tower.set_name(&format!("SkylineSpire{i}"));
            tower.set_mesh(&mesh_cache.box_unit);
            tower.set_scale(Vector3::new(w, h, w));
            tower.set_material_override(&mats.skyscraper_glass);
            tower.set_cast_shadows_setting(ShadowCastingSetting::OFF);
            tower.set_position(Vector3::new(x, gy + h * 0.5, z));
            root.add_child(&tower);
        }

        // Key distant landmark silhouettes (hidden once full interior chunk streams in; shadow-free)
        for &id in &[
            LandmarkId::ObservationDome,
            LandmarkId::CoastalLighthouse,
            LandmarkId::WaterTower,
            LandmarkId::FireLookout,
            LandmarkId::RedBarnWindmill,
            LandmarkId::ClockTowerPlaza,
            LandmarkId::CarnivalPier,
        ] {
            let spec = id.spec();
            let gy = map.height(spec.x, spec.z);
            let mut n = Node3D::new_alloc();
            n.set_position(Vector3::new(spec.x, gy, spec.z));
            let mut m = MeshInstance3D::new_alloc();
            m.set_cast_shadows_setting(ShadowCastingSetting::OFF);
            match id {
                LandmarkId::ObservationDome => {
                    m.set_mesh(&mesh_cache.sphere_16x8);
                    m.set_scale(Vector3::new(56.0, 52.0, 56.0));
                    m.set_material_override(&mats.glass_dome);
                    m.set_position(Vector3::new(0.0, 18.0, 0.0));
                }
                LandmarkId::CoastalLighthouse => {
                    m.set_mesh(&mesh_cache.cyl_12);
                    m.set_scale(Vector3::new(8.6, 32.0, 8.6));
                    m.set_material_override(&mats.lighthouse_stripe);
                    m.set_position(Vector3::new(0.0, 16.0, 0.0));
                }
                LandmarkId::WaterTower => {
                    m.set_mesh(&mesh_cache.cyl_12);
                    m.set_scale(Vector3::new(11.0, 9.0, 11.0));
                    m.set_material_override(&mats.steel);
                    m.set_position(Vector3::new(0.0, 22.0, 0.0));
                }
                LandmarkId::FireLookout => {
                    m.set_mesh(&mesh_cache.box_unit);
                    m.set_scale(Vector3::new(7.0, 26.0, 7.0));
                    m.set_material_override(&mats.wood_dark);
                    m.set_position(Vector3::new(0.0, 14.0, 0.0));
                }
                LandmarkId::RedBarnWindmill => {
                    m.set_mesh(&mesh_cache.box_unit);
                    m.set_scale(Vector3::new(16.0, 14.0, 22.0));
                    m.set_material_override(&mats.red_barn);
                    m.set_position(Vector3::new(0.0, 7.0, 0.0));
                }
                LandmarkId::ClockTowerPlaza => {
                    m.set_mesh(&mesh_cache.box_unit);
                    m.set_scale(Vector3::new(9.0, 36.0, 9.0));
                    m.set_material_override(&mats.brick);
                    m.set_position(Vector3::new(0.0, 18.0, 0.0));
                }
                LandmarkId::CarnivalPier => {
                    m.set_mesh(&mesh_cache.torus_12x6);
                    m.set_scale(Vector3::splat(30.4));
                    m.set_material_override(&mats.gold);
                    m.set_rotation(Vector3::new(std::f32::consts::FRAC_PI_2, 0.0, 0.0));
                    m.set_position(Vector3::new(0.0, 19.0, 0.0));
                }
                _ => continue,
            }
            n.add_child(&m);
            root.add_child(&n);
            out.insert(id, n);
        }

        out
    }

    /// Stream terrain chunks asynchronously and Hero Chaos Zones around `focus_pos`.
    /// When `sync_all = true` (boot/teleport), only the immediate `1x1` landing chunk builds
    /// synchronously; the surrounding `5x5` ring is queued on the background worker thread.
    pub fn update<F>(
        &mut self,
        mats: &MaterialPalette,
        mesh_cache: &MeshCache,
        focus_pos: Vector3,
        sync_all: bool,
        mut build_landmark: F,
    ) -> StreamEvent
    where
        F: FnMut(LandmarkId, Vector3) -> LandmarkBuildOutput,
    {
        self.update_ocean_clipmap(focus_pos);
        let center_c = world_to_chunk(focus_pos.x, focus_pos.z);

        // Drop distant terrain chunks using reused scratch Vec
        self.drop_keys_scratch.clear();
        for &key in self.loaded_chunks.keys() {
            if (key.0 - center_c.0).abs() > CHUNK_DROP_RADIUS
                || (key.1 - center_c.1).abs() > CHUNK_DROP_RADIUS
            {
                self.drop_keys_scratch.push(key);
            }
        }
        for key in self.drop_keys_scratch.drain(..) {
            if let Some(mut node) = self.loaded_chunks.remove(&key) {
                node.queue_free();
            }
        }

        // Drain newly completed worker chunks into our local commit queue (dropping stale results)
        self.drain_worker_results(center_c);

        // On boot/teleport, build only the immediate 1x1 landing chunk synchronously
        if sync_all && !self.loaded_chunks.contains_key(&center_c) {
            let data = build_terrain_chunk_data(&self.map, center_c.0, center_c.1);
            let node = commit_terrain_chunk(&data, mats, mesh_cache);
            self.terrain_root.add_child(&node);
            self.loaded_chunks.insert(center_c, node);
            self.pending_commit_keys.remove(&center_c);
        } else {
            self.commit_pending_chunks(center_c, mats, mesh_cache);
        }

        // Queue missing 5x5 chunks sorted nearest-first onto the background worker
        self.queue_missing_chunks(center_c, mats, mesh_cache);
        self.last_center_chunk = Some(center_c);

        // Stream all 27 Hero Chaos Zones using dist_sq culling
        let mut activated = Vec::new();
        let mut deactivated = Vec::new();
        let active_r = if sync_all {
            LANDMARK_ACTIVE_RADIUS_SYNC_M
        } else {
            LANDMARK_ACTIVE_RADIUS_PLAY_M
        };
        let active_r_sq = active_r * active_r;
        let drop_lm_r_sq = LANDMARK_DROP_RADIUS_M * LANDMARK_DROP_RADIUS_M;

        for spec in LANDMARKS.iter() {
            let dx = focus_pos.x - spec.x;
            let dz = focus_pos.z - spec.z;
            let dist_sq = dx * dx + dz * dz;
            if dist_sq <= active_r_sq && !self.loaded_landmarks.contains_key(&spec.id) {
                let origin = Vector3::new(spec.x, self.map.height(spec.x, spec.z), spec.z);
                let out = build_landmark(spec.id, origin);
                self.landmark_root.add_child(&out.root);
                self.loaded_landmarks.insert(spec.id, out.root.clone());
                if let Some(sil) = self.silhouettes.get_mut(&spec.id) {
                    sil.set_visible(false);
                }
                activated.push(out);
            } else if dist_sq > drop_lm_r_sq && self.loaded_landmarks.contains_key(&spec.id) {
                if let Some(mut node) = self.loaded_landmarks.remove(&spec.id) {
                    node.queue_free();
                }
                if let Some(sil) = self.silhouettes.get_mut(&spec.id) {
                    sil.set_visible(true);
                }
                deactivated.push(spec.id);
            }
        }

        StreamEvent {
            activated,
            deactivated,
        }
    }

    fn update_ocean_clipmap(&mut self, focus_pos: Vector3) {
        let sx = (focus_pos.x / OCEAN_INNER_SNAP_M).round() as i32;
        let sz = (focus_pos.z / OCEAN_INNER_SNAP_M).round() as i32;
        if self.last_ocean_snap == Some((sx, sz)) {
            return;
        }
        self.last_ocean_snap = Some((sx, sz));
        self.ocean_root.set_position(Vector3::new(
            sx as f32 * OCEAN_INNER_SNAP_M,
            SEA_LEVEL,
            sz as f32 * OCEAN_INNER_SNAP_M,
        ));
    }

    fn drain_worker_results(&mut self, center_c: (i32, i32)) {
        let Some(worker) = self.worker.as_ref() else {
            return;
        };
        loop {
            match worker.res_rx.try_recv() {
                Ok(data) => {
                    let key = (data.cx, data.cz);
                    self.in_flight_chunks.remove(&key);
                    let in_range = (key.0 - center_c.0).abs() <= CHUNK_DROP_RADIUS
                        && (key.1 - center_c.1).abs() <= CHUNK_DROP_RADIUS;
                    if in_range
                        && !self.loaded_chunks.contains_key(&key)
                        && self.pending_commit_keys.insert(key)
                    {
                        self.pending_commits.push_back(data);
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    godot_error!("chunk-worker disconnected unexpectedly");
                    self.worker = None;
                    break;
                }
            }
        }
    }

    fn commit_pending_chunks(
        &mut self,
        center_c: (i32, i32),
        mats: &MaterialPalette,
        mesh_cache: &MeshCache,
    ) {
        let mut committed = 0usize;
        while committed < MAX_CHUNK_COMMITS_PER_FRAME {
            let Some(data) = self.pending_commits.pop_front() else {
                break;
            };
            let key = (data.cx, data.cz);
            self.pending_commit_keys.remove(&key);
            let in_range = (key.0 - center_c.0).abs() <= CHUNK_DROP_RADIUS
                && (key.1 - center_c.1).abs() <= CHUNK_DROP_RADIUS;
            if !in_range || self.loaded_chunks.contains_key(&key) {
                continue;
            }
            let node = commit_terrain_chunk(&data, mats, mesh_cache);
            self.terrain_root.add_child(&node);
            self.loaded_chunks.insert(key, node);
            committed += 1;
        }
    }

    fn queue_missing_chunks(
        &mut self,
        center_c: (i32, i32),
        mats: &MaterialPalette,
        mesh_cache: &MeshCache,
    ) {
        self.request_keys_scratch.clear();
        for dz in -CHUNK_LOAD_RADIUS..=CHUNK_LOAD_RADIUS {
            for dx in -CHUNK_LOAD_RADIUS..=CHUNK_LOAD_RADIUS {
                let key = (center_c.0 + dx, center_c.1 + dz);
                if self.loaded_chunks.contains_key(&key)
                    || self.in_flight_chunks.contains(&key)
                    || self.pending_commit_keys.contains(&key)
                {
                    continue;
                }
                self.request_keys_scratch.push(key);
            }
        }
        self.request_keys_scratch.sort_by_key(|&(cx, cz)| {
            let dx = cx - center_c.0;
            let dz = cz - center_c.1;
            dx * dx + dz * dz
        });

        if let Some(worker) = self.worker.as_mut() {
            if let Some(tx) = worker.req_tx.as_ref() {
                let mut disconnected = false;
                for &key in &self.request_keys_scratch {
                    if tx.send(key).is_ok() {
                        self.in_flight_chunks.insert(key);
                    } else {
                        disconnected = true;
                        break;
                    }
                }
                if disconnected {
                    godot_error!("chunk-worker channel closed while queueing chunks");
                    self.worker = None;
                }
            }
        } else if let Some(&key) = self.request_keys_scratch.first() {
            // Fallback only if OS thread creation failed at startup.
            let data = build_terrain_chunk_data(&self.map, key.0, key.1);
            let node = commit_terrain_chunk(&data, mats, mesh_cache);
            self.terrain_root.add_child(&node);
            self.loaded_chunks.insert(key, node);
        }
    }

    /// Gracefully stop and join the background chunk worker thread before scene teardown.
    pub fn shutdown(&mut self) {
        if let Some(mut worker) = self.worker.take() {
            drop(worker.req_tx.take());
            if let Some(handle) = worker.handle.take() {
                if handle.join().is_err() {
                    godot_error!("chunk-worker thread panicked during shutdown");
                }
            }
        }
        self.in_flight_chunks.clear();
        self.pending_commits.clear();
        self.pending_commit_keys.clear();
    }

    pub fn loaded_chunk_count(&self) -> usize {
        self.loaded_chunks.len()
    }

    pub fn loaded_landmark_count(&self) -> usize {
        self.loaded_landmarks.len()
    }
}

impl Drop for WorldStreamer {
    fn drop(&mut self) {
        self.shutdown();
    }
}
