//! Animated rail loop trains plus rideable Mine Cart, Golf Cart, and buoyant River Kayak.

use crate::world::island_map::{IslandMap, RailLoopId, SEA_LEVEL};
use crate::world::landmarks::LandmarkId;
use crate::world::materials::MaterialPalette;
use godot::classes::{BoxMesh, CylinderMesh, MeshInstance3D, Node3D};
use godot::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VehicleKind {
    RailTrain(RailLoopId),
    MineCart,
    GolfCart,
    RiverKayak,
}

pub struct Vehicle {
    pub kind: VehicleKind,
    pub node: Gd<Node3D>,
    pub pos: Vector3,
    pub yaw: f32,
    pub speed: f32,
    pub rail_t: f32,
    pub label: &'static str,
    pub mine_origin: Vector3,
    pub mine_yaw: f32,
    pub mine_progress: f32,
}

pub struct VehicleWorld {
    pub root: Gd<Node3D>,
    pub vehicles: Vec<Vehicle>,
}

impl VehicleWorld {
    pub fn new(parent: &mut Gd<Node3D>, map: &IslandMap, mats: &MaterialPalette) -> Self {
        let mut root = Node3D::new_alloc();
        root.set_name("Vehicles");
        parent.add_child(&root);

        let mut vehicles = Vec::new();

        // 1) Main Rail Loop multi-car express train!
        vehicles.push(Self::spawn_train(&mut root, RailLoopId::MainLoop, 0.02, map, mats));
        // 2) Megalopolis perimeter loop train!
        vehicles.push(Self::spawn_train(&mut root, RailLoopId::MegalopolisLoop, 0.15, map, mats));

        // 3) Mine Cart at Historic Cave & Mine Tour!
        let mine_spec = LandmarkId::HistoricCaveMine.spec();
        let mine_origin = Vector3::new(mine_spec.x, map.height(mine_spec.x, mine_spec.z) + 0.6, mine_spec.z);
        let mut mc = Node3D::new_alloc();
        mc.set_name("MineCart");
        Self::add_box(&mut mc, Vector3::new(0.0, 0.55, 0.0), Vector3::new(1.5, 0.9, 2.3), &mats.steel_dark);
        Self::add_box(&mut mc, Vector3::new(0.0, 0.95, 0.0), Vector3::new(1.3, 0.3, 2.0), &mats.gold);
        mc.set_position(mine_origin);
        mc.set_rotation(Vector3::new(0.0, mine_spec.yaw, 0.0));
        root.add_child(&mc);
        vehicles.push(Vehicle {
            kind: VehicleKind::MineCart,
            node: mc,
            pos: mine_origin,
            yaw: mine_spec.yaw,
            speed: 0.0,
            rail_t: 0.0,
            label: "Mine Cart",
            mine_origin,
            mine_yaw: mine_spec.yaw,
            mine_progress: 0.0,
        });

        // 4) Drivable Golf Cart at Community Golf Course!
        let golf_spec = LandmarkId::GolfCourseClubhouse.spec();
        let golf_pos = Vector3::new(golf_spec.x + 8.0, map.height(golf_spec.x + 8.0, golf_spec.z + 14.0) + 0.3, golf_spec.z + 14.0);
        let mut gc = Node3D::new_alloc();
        gc.set_name("GolfCart");
        Self::add_box(&mut gc, Vector3::new(0.0, 0.65, 0.0), Vector3::new(1.65, 0.85, 2.6), &mats.cream_wall);
        Self::add_box(&mut gc, Vector3::new(0.0, 1.85, 0.0), Vector3::new(1.75, 0.14, 2.4), &mats.pastel_mint);
        for (px, pz) in [(-0.7, -0.9), (0.7, -0.9), (-0.7, 0.9), (0.7, 0.9)] {
            Self::add_box(&mut gc, Vector3::new(px, 1.32, pz), Vector3::new(0.1, 1.0, 0.1), &mats.steel);
        }
        gc.set_position(golf_pos);
        root.add_child(&gc);
        vehicles.push(Vehicle {
            kind: VehicleKind::GolfCart,
            node: gc,
            pos: golf_pos,
            yaw: golf_spec.yaw,
            speed: 0.0,
            rail_t: 0.0,
            label: "Golf Cart",
            mine_origin: golf_pos,
            mine_yaw: golf_spec.yaw,
            mine_progress: 0.0,
        });

        // 5) Buoyant bright River Kayak at River Kayak & Picnic Site!
        let k_spec = LandmarkId::RiverKayakPicnic.spec();
        let k_pos = Vector3::new(k_spec.x + 16.0, SEA_LEVEL + 0.45, k_spec.z + 2.0);
        let mut ky = Node3D::new_alloc();
        ky.set_name("RiverKayak");
        Self::add_box(&mut ky, Vector3::new(0.0, 0.25, 0.0), Vector3::new(0.95, 0.36, 3.6), &mats.pastel_yellow);
        Self::add_box(&mut ky, Vector3::new(0.0, 0.42, 0.0), Vector3::new(0.68, 0.12, 1.2), &mats.apple_red);
        ky.set_position(k_pos);
        root.add_child(&ky);
        vehicles.push(Vehicle {
            kind: VehicleKind::RiverKayak,
            node: ky,
            pos: k_pos,
            yaw: k_spec.yaw,
            speed: 0.0,
            rail_t: 0.0,
            label: "River Kayak",
            mine_origin: k_pos,
            mine_yaw: k_spec.yaw,
            mine_progress: 0.0,
        });

        Self { root, vehicles }
    }

    fn add_box(parent: &mut Gd<Node3D>, pos: Vector3, sz: Vector3, mat: &Gd<godot::classes::StandardMaterial3D>) {
        let mut mi = MeshInstance3D::new_alloc();
        let mut bm = BoxMesh::new_gd();
        bm.set_size(sz);
        mi.set_mesh(&bm);
        mi.set_material_override(mat);
        mi.set_position(pos);
        parent.add_child(&mi);
    }

    fn spawn_train(
        root: &mut Gd<Node3D>,
        loop_id: RailLoopId,
        start_t: f32,
        map: &IslandMap,
        mats: &MaterialPalette,
    ) -> Vehicle {
        let mut train = Node3D::new_alloc();
        train.set_name(&format!("Train_{loop_id:?}"));
        // Locomotive engine
        Self::add_box(&mut train, Vector3::new(0.0, 2.0, 0.0), Vector3::new(3.2, 3.0, 8.6), &mats.bridge_red);
        Self::add_box(&mut train, Vector3::new(0.0, 3.9, -1.6), Vector3::new(2.8, 1.2, 3.6), &mats.steel_dark);
        let mut stack = MeshInstance3D::new_alloc();
        let mut sc = CylinderMesh::new_gd();
        sc.set_top_radius(0.55);
        sc.set_bottom_radius(0.45);
        sc.set_height(1.8);
        stack.set_mesh(&sc);
        stack.set_material_override(&mats.gold);
        stack.set_position(Vector3::new(0.0, 4.2, 2.6));
        train.add_child(&stack);
        // Open flatbed passenger cars behind engine!
        for c in 1..=2 {
            let cz = -(c as f32 * 9.8);
            Self::add_box(&mut train, Vector3::new(0.0, 1.1, cz), Vector3::new(3.1, 0.6, 8.4), &mats.wood_dark);
            Self::add_box(&mut train, Vector3::new(0.0, 1.8, cz), Vector3::new(3.0, 0.8, 7.6), &mats.pastel_yellow);
        }

        let (p, dir) = map.sample_rail_loop(loop_id, start_t);
        let y = map.height(p[0], p[1]).max(SEA_LEVEL + 1.0) + 0.35;
        let yaw = dir[0].atan2(dir[1]);
        train.set_position(Vector3::new(p[0], y, p[1]));
        train.set_rotation(Vector3::new(0.0, yaw, 0.0));
        root.add_child(&train);

        Vehicle {
            kind: VehicleKind::RailTrain(loop_id),
            node: train,
            pos: Vector3::new(p[0], y, p[1]),
            yaw,
            speed: 22.0,
            rail_t: start_t,
            label: match loop_id {
                RailLoopId::MainLoop => "Island Loop Train",
                RailLoopId::MegalopolisLoop => "Peninsula Train",
            },
            mine_origin: Vector3::ZERO,
            mine_yaw: yaw,
            mine_progress: 0.0,
        }
    }

    pub fn update(
        &mut self,
        dt: f32,
        map: &IslandMap,
        mounted_idx: Option<usize>,
        throttle: f32,
        steer: f32,
    ) -> Option<(Vector3, f32)> {
        let mut rider_pose = None;

        for (i, v) in self.vehicles.iter_mut().enumerate() {
            let is_ridden = mounted_idx == Some(i);
            match v.kind {
                VehicleKind::RailTrain(loop_id) => {
                    let len = map.rail_loop_length(loop_id).max(100.0);
                    v.rail_t = (v.rail_t + (v.speed * dt) / len).rem_euclid(1.0);
                    let (p, dir) = map.sample_rail_loop(loop_id, v.rail_t);
                    let y = map.height(p[0], p[1]).max(SEA_LEVEL + 1.0) + 0.35;
                    v.pos = Vector3::new(p[0], y, p[1]);
                    v.yaw = dir[0].atan2(dir[1]);
                    v.node.set_position(v.pos);
                    v.node.set_rotation(Vector3::new(0.0, v.yaw, 0.0));
                    if is_ridden {
                        rider_pose = Some((v.pos + Vector3::new(0.0, 2.5, 0.0), v.yaw));
                    }
                }
                VehicleKind::MineCart => {
                    if is_ridden {
                        v.speed = (v.speed + (throttle * 26.0 + 6.0) * dt).clamp(-10.0, 28.0);
                        v.mine_progress = (v.mine_progress + v.speed * dt).clamp(-10.0, 28.0);
                        let fwd = Vector3::new(v.mine_yaw.sin(), 0.0, v.mine_yaw.cos());
                        v.pos = v.mine_origin + fwd * v.mine_progress;
                        v.pos.y = map.height(v.pos.x, v.pos.z) + 0.55;
                        v.node.set_position(v.pos);
                        rider_pose = Some((v.pos + Vector3::new(0.0, 1.35, 0.0), v.mine_yaw));
                    }
                }
                VehicleKind::GolfCart => {
                    if is_ridden {
                        v.speed = (v.speed + throttle * 24.0 * dt).clamp(-10.0, 26.0);
                        if throttle.abs() < 0.05 {
                            v.speed *= 0.94;
                        }
                        v.yaw -= steer * 2.1 * dt * (v.speed.abs() / 6.0).clamp(0.4, 1.2);
                        let fwd = Vector3::new(v.yaw.sin(), 0.0, v.yaw.cos());
                        v.pos += fwd * v.speed * dt;
                        v.pos.y = map.height(v.pos.x, v.pos.z) + 0.35;
                        v.node.set_position(v.pos);
                        v.node.set_rotation(Vector3::new(0.0, v.yaw, 0.0));
                        rider_pose = Some((v.pos + Vector3::new(0.0, 1.5, 0.0), v.yaw));
                    }
                }
                VehicleKind::RiverKayak => {
                    if is_ridden {
                        v.speed = (v.speed + throttle * 18.0 * dt).clamp(-6.0, 18.0);
                        if throttle.abs() < 0.05 {
                            v.speed *= 0.95;
                        }
                        v.yaw -= steer * 2.2 * dt;
                        let fwd = Vector3::new(v.yaw.sin(), 0.0, v.yaw.cos());
                        v.pos += fwd * v.speed * dt;
                        let ground = map.height(v.pos.x, v.pos.z);
                        v.pos.y = ground.max(SEA_LEVEL) + 0.38;
                        v.node.set_position(v.pos);
                        v.node.set_rotation(Vector3::new(0.0, v.yaw, 0.0));
                        rider_pose = Some((v.pos + Vector3::new(0.0, 0.95, 0.0), v.yaw));
                    }
                }
            }
        }
        rider_pose
    }

    pub fn find_nearest(&self, pos: Vector3, max_dist: f32) -> Option<(usize, &'static str, f32)> {
        let mut best: Option<(usize, &'static str, f32)> = None;
        for (i, v) in self.vehicles.iter().enumerate() {
            let d = (v.pos - pos).length();
            if d <= max_dist && best.map(|b| d < b.2).unwrap_or(true) {
                best = Some((i, v.label, d));
            }
        }
        best
    }
}
