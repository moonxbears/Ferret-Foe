//! Streamed `RigidBody3D` chaos props, radial impulses, hoard tether delivery, and stunt impact detection.
//!
//! Uses shared `MeshCache` low-poly primitives and canonical `Shape3D` templates by `PropKind`,
//! disables shadows on small/transparent props, skips sleeping bodies, and reuses a scratch event buffer.

use crate::world::builders::{GagTrigger, HoardDenInfo, PropKind, PropSpawn, SpinTarget};
use crate::world::landmarks::LandmarkId;
use crate::world::materials::MaterialPalette;
use crate::world::mesh_cache::MeshCache;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::{
    ArrayMesh, CollisionShape3D, MeshInstance3D, Node3D, RigidBody3D, StandardMaterial3D,
};
use godot::prelude::*;

pub struct ChaosProp {
    pub body: Gd<RigidBody3D>,
    pub kind: PropKind,
    pub landmark: LandmarkId,
    pub last_vel: Vector3,
    pub impact_cooldown: f32,
    pub hoardable: bool,
    pub label: &'static str,
    pub stunt_label: &'static str,
    pub points: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct ImpactEvent {
    pub landmark: LandmarkId,
    pub stunt: &'static str,
    pub points: u32,
    pub is_glass: bool,
    pub pos: Vector3,
}

pub struct PropWorld {
    pub root: Gd<Node3D>,
    pub props: Vec<ChaosProp>,
    pub gags: Vec<GagTrigger>,
    pub hoard_dens: Vec<HoardDenInfo>,
    pub spinners: Vec<SpinTarget>,
    scratch_events: Vec<ImpactEvent>,
}

fn add_part(
    body: &mut Gd<RigidBody3D>,
    mesh: &Gd<ArrayMesh>,
    mat: &Gd<StandardMaterial3D>,
    pos: Vector3,
    scale: Vector3,
    cast_shadow: bool,
) {
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_mesh(mesh);
    mi.set_material_override(mat);
    mi.set_position(pos);
    mi.set_scale(scale);
    if !cast_shadow {
        mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    }
    body.add_child(&mi);
}

fn prop_collider_offset_y(kind: PropKind) -> f32 {
    match kind {
        PropKind::MarbleBust => 0.10,
        PropKind::VelvetStanchion => 0.04,
        PropKind::GlassCase => -0.125,
        PropKind::ShoppingCart => 0.20,
        PropKind::GrillProp => 0.10,
        PropKind::PottedPlant => 0.12,
        _ => 0.0,
    }
}

impl PropWorld {
    pub fn new(parent: &mut Gd<Node3D>) -> Self {
        let mut root = Node3D::new_alloc();
        root.set_name("ChaosProps");
        parent.add_child(&root);
        Self {
            root,
            props: Vec::new(),
            gags: Vec::new(),
            hoard_dens: Vec::new(),
            spinners: Vec::new(),
            scratch_events: Vec::with_capacity(16),
        }
    }

    pub fn spawn_batch(
        &mut self,
        spawns: &[PropSpawn],
        gags: Vec<GagTrigger>,
        hoard_den: HoardDenInfo,
        spinners: Vec<SpinTarget>,
        mats: &MaterialPalette,
        mesh_cache: &MeshCache,
    ) {
        for s in spawns {
            self.spawn_prop(s, mats, mesh_cache);
        }
        self.gags.extend(gags);
        self.hoard_dens.push(hoard_den);
        self.spinners.extend(spinners);
    }

    pub fn despawn_landmark(&mut self, id: LandmarkId) {
        let mut i = 0;
        while i < self.props.len() {
            if self.props[i].landmark == id {
                let mut dead = self.props.swap_remove(i);
                dead.body.queue_free();
            } else {
                i += 1;
            }
        }
        self.gags.retain(|g| g.landmark != id);
        self.hoard_dens.retain(|h| h.landmark != id);
        self.spinners.retain(|s| s.node.is_instance_valid());
    }

    fn prop_meta(kind: PropKind) -> (&'static str, &'static str, u32, f32, bool) {
        match kind {
            PropKind::MarbleBust => ("Marble Bust", "ART CRITIC!", 180, 14.0, true),
            PropKind::Painting => ("Painting", "HEIST MASTER!", 150, 4.0, true),
            PropKind::VelvetStanchion => ("Rope Post", "VIP CRASHER!", 60, 5.0, false),
            PropKind::GlassCase => ("Display Case", "SMASH & GRAB!", 160, 10.0, false),
            PropKind::CoffeeCup => ("Coffee Cup", "CAFFEINE SPILL!", 50, 0.8, true),
            PropKind::Apple => ("Apple", "APPLE BANDIT!", 45, 0.7, true),
            PropKind::AppleBasket => ("Apple Basket", "ORCHARD WRECK!", 110, 4.5, true),
            PropKind::CiderBarrel => ("Cider Barrel", "CIDER ROLL!", 100, 9.0, false),
            PropKind::HayBale => ("Hay Bale", "HAYMAKER!", 80, 8.0, false),
            PropKind::MilkCan => ("Milk Can", "MILK RUN!", 70, 3.0, true),
            PropKind::SeafoodCrate => ("Seafood Crate", "CRATE CRASH!", 90, 5.0, false),
            PropKind::FloppyFish => ("Floppy Fish", "FISH AVALANCHE!", 85, 1.5, true),
            PropKind::ShoppingCart => ("Shopping Cart", "AISLE BOWLING!", 110, 6.5, false),
            PropKind::CanStack => ("Can Stack", "STRIKE!", 95, 2.2, true),
            PropKind::BeachBall => ("Beach Ball", "POOL PARTY!", 55, 0.6, true),
            PropKind::GrillProp => ("BBQ Grill", "GRILL FLIP!", 120, 7.0, false),
            PropKind::RedSoloCupProp => ("Solo Cup", "CUP TOWER!", 45, 0.4, true),
            PropKind::PlanetOrb => ("Planet Orb", "ORBITAL OUTLAW!", 150, 4.2, true),
            PropKind::ModelShip => ("Model Ship", "CAPTAIN CHAOS!", 140, 2.8, true),
            PropKind::Cannonball => ("Cannonball", "HEAVY METAL!", 100, 12.0, true),
            PropKind::Barrel => ("Barrel", "BARREL ROLL!", 75, 5.5, false),
            PropKind::GolfBall => ("Golf Ball", "FORE!", 60, 1.1, true),
            PropKind::PottedPlant => ("Potted Plant", "POT SMASH!", 80, 3.6, true),
            PropKind::Instrument => ("Band Instrument", "ENCORE WRECK!", 130, 3.2, true),
            PropKind::Balloon => ("Carnival Balloon", "POP & BOUNCE!", 65, 0.4, true),
        }
    }

    fn spawn_prop(&mut self, sp: &PropSpawn, mats: &MaterialPalette, mc: &MeshCache) {
        let (label, stunt_label, points, mass, hoardable) = Self::prop_meta(sp.kind);
        let mut rb = RigidBody3D::new_alloc();
        rb.set_name(&format!("Prop_{:?}", sp.kind));
        rb.set_mass(mass);
        rb.set_position(sp.pos);
        rb.set_rotation(Vector3::new(0.0, sp.yaw, 0.0));

        let s = sp.scale;
        let (_template_mesh, template_shape) = mc.prop_template(sp.kind);
        let mut cs = CollisionShape3D::new_alloc();
        cs.set_shape(&template_shape);
        cs.set_position(Vector3::new(0.0, prop_collider_offset_y(sp.kind) * s, 0.0));
        if (s - 1.0).abs() > 0.001 {
            cs.set_scale(Vector3::splat(s));
        }
        rb.add_child(&cs);

        // Unit primitive scales: box_unit = 1x1x1, cyl_* / sphere_* = radius 0.5, height 1.0.
        match sp.kind {
            PropKind::MarbleBust => {
                add_part(&mut rb, &mc.box_unit, &mats.marble, Vector3::new(0.0, -0.32 * s, 0.0), Vector3::new(0.56 * s, 0.18 * s, 0.52 * s), true);
                add_part(&mut rb, &mc.box_unit, &mats.marble, Vector3::ZERO, Vector3::new(0.62 * s, 0.44 * s, 0.36 * s), true);
                add_part(&mut rb, &mc.sphere_16x8, &mats.marble, Vector3::new(0.0, 0.42 * s, 0.02 * s), Vector3::new(0.48 * s, 0.52 * s, 0.48 * s), true);
                add_part(&mut rb, &mc.box_unit, &mats.marble_dark, Vector3::new(0.0, 0.34 * s, 0.22 * s), Vector3::new(0.28 * s, 0.07 * s, 0.08 * s), false);
            }
            PropKind::VelvetStanchion => {
                add_part(&mut rb, &mc.cyl_12, &mats.gold, Vector3::new(0.0, -0.38 * s, 0.0), Vector3::new(0.38 * s, 0.08 * s, 0.38 * s), true);
                add_part(&mut rb, &mc.cyl_8, &mats.gold, Vector3::new(0.0, 0.05 * s, 0.0), Vector3::new(0.09 * s, 0.85 * s, 0.09 * s), true);
                add_part(&mut rb, &mc.sphere_12x6, &mats.gold, Vector3::new(0.0, 0.50 * s, 0.0), Vector3::new(0.15 * s, 0.15 * s, 0.15 * s), false);
                add_part(&mut rb, &mc.box_unit, &mats.velvet_red, Vector3::new(0.65 * s, 0.28 * s, 0.0), Vector3::new(1.2 * s, 0.06 * s, 0.06 * s), false);
            }
            PropKind::GlassCase => {
                add_part(&mut rb, &mc.box_unit, &mats.marble, Vector3::new(0.0, -0.45 * s, 0.0), Vector3::new(0.95 * s, 0.9 * s, 0.95 * s), true);
                add_part(&mut rb, &mc.box_unit, &mats.glass_cyan, Vector3::new(0.0, 0.32 * s, 0.0), Vector3::new(0.88 * s, 0.65 * s, 0.88 * s), false);
                add_part(&mut rb, &mc.sphere_12x6, &mats.marble_dark, Vector3::new(0.0, 0.22 * s, 0.0), Vector3::new(0.44 * s, 0.32 * s, 0.44 * s), false);
            }
            PropKind::Apple => {
                add_part(&mut rb, &mc.sphere_12x6, &mats.apple_red, Vector3::ZERO, Vector3::new(0.44 * s, 0.42 * s, 0.44 * s), false);
                add_part(&mut rb, &mc.box_unit, &mats.wood_dark, Vector3::new(0.0, 0.22 * s, 0.0), Vector3::new(0.05 * s, 0.12 * s, 0.05 * s), false);
            }
            PropKind::AppleBasket => {
                add_part(&mut rb, &mc.cyl_12, &mats.wood_plank, Vector3::ZERO, Vector3::new(0.88 * s, 0.58 * s, 0.88 * s), true);
                for (ax, az) in [(-0.16, -0.10), (0.16, -0.10), (0.0, 0.16), (0.0, 0.0)] {
                    add_part(&mut rb, &mc.sphere_12x6, &mats.apple_red, Vector3::new(ax * s, 0.30 * s, az * s), Vector3::new(0.34 * s, 0.32 * s, 0.34 * s), false);
                }
            }
            PropKind::CiderBarrel | PropKind::Barrel => {
                add_part(&mut rb, &mc.cyl_12, &mats.wood_dark, Vector3::ZERO, Vector3::new(0.84 * s, 0.96 * s, 0.84 * s), true);
                add_part(&mut rb, &mc.cyl_12, &mats.steel_dark, Vector3::new(0.0, 0.28 * s, 0.0), Vector3::new(0.88 * s, 0.08 * s, 0.88 * s), false);
                add_part(&mut rb, &mc.cyl_12, &mats.steel_dark, Vector3::new(0.0, -0.28 * s, 0.0), Vector3::new(0.88 * s, 0.08 * s, 0.88 * s), false);
            }
            PropKind::HayBale => {
                add_part(&mut rb, &mc.box_unit, &mats.hay_gold, Vector3::ZERO, Vector3::new(1.15 * s, 0.72 * s, 0.78 * s), true);
            }
            PropKind::MilkCan => {
                add_part(&mut rb, &mc.cyl_12, &mats.steel, Vector3::ZERO, Vector3::new(0.46 * s, 0.78 * s, 0.46 * s), true);
            }
            PropKind::SeafoodCrate => {
                add_part(&mut rb, &mc.box_unit, &mats.wood_plank, Vector3::ZERO, Vector3::new(1.0 * s, 0.65 * s, 0.75 * s), true);
            }
            PropKind::FloppyFish => {
                add_part(&mut rb, &mc.sphere_12x6, &mats.pastel_blue, Vector3::ZERO, Vector3::new(0.40 * s, 0.64 * s, 0.40 * s), false);
                add_part(&mut rb, &mc.box_unit, &mats.pastel_coral, Vector3::new(0.0, 0.0, -0.36 * s), Vector3::new(0.06 * s, 0.32 * s, 0.22 * s), false);
            }
            PropKind::ShoppingCart => {
                add_part(&mut rb, &mc.box_unit, &mats.steel, Vector3::new(0.0, 0.2 * s, 0.0), Vector3::new(0.75 * s, 0.62 * s, 1.05 * s), true);
                add_part(&mut rb, &mc.box_unit, &mats.apple_red, Vector3::new(0.0, 0.56 * s, -0.52 * s), Vector3::new(0.78 * s, 0.1 * s, 0.1 * s), false);
            }
            PropKind::CanStack => {
                add_part(&mut rb, &mc.cyl_12, &mats.apple_red, Vector3::ZERO, Vector3::new(0.56 * s, 0.62 * s, 0.56 * s), true);
            }
            PropKind::CoffeeCup | PropKind::RedSoloCupProp => {
                let mat = if sp.kind == PropKind::RedSoloCupProp {
                    &mats.cup_red
                } else {
                    &mats.cream_wall
                };
                add_part(&mut rb, &mc.cyl_8, mat, Vector3::ZERO, Vector3::new(0.24 * s, 0.28 * s, 0.24 * s), false);
            }
            PropKind::BeachBall | PropKind::Balloon => {
                let mat = if sp.kind == PropKind::Balloon {
                    &mats.pastel_coral
                } else {
                    &mats.pastel_yellow
                };
                add_part(&mut rb, &mc.sphere_12x6, mat, Vector3::ZERO, Vector3::new(0.84 * s, 0.84 * s, 0.84 * s), false);
                rb.set_gravity_scale(if sp.kind == PropKind::Balloon { 0.12 } else { 0.55 });
            }
            PropKind::GrillProp => {
                add_part(&mut rb, &mc.sphere_12x6, &mats.steel_dark, Vector3::new(0.0, 0.18 * s, 0.0), Vector3::new(0.84 * s, 0.56 * s, 0.84 * s), true);
                add_part(&mut rb, &mc.cyl_8, &mats.steel, Vector3::new(0.0, -0.22 * s, 0.0), Vector3::new(0.16 * s, 0.55 * s, 0.16 * s), true);
            }
            PropKind::PlanetOrb => {
                add_part(&mut rb, &mc.sphere_16x8, &mats.pastel_blue, Vector3::ZERO, Vector3::new(1.1 * s, 1.1 * s, 1.1 * s), true);
                add_part(&mut rb, &mc.cyl_12, &mats.gold, Vector3::ZERO, Vector3::new(1.84 * s, 0.06 * s, 1.84 * s), false);
            }
            PropKind::ModelShip => {
                add_part(&mut rb, &mc.box_unit, &mats.wood_dark, Vector3::ZERO, Vector3::new(0.48 * s, 0.26 * s, 1.1 * s), true);
                add_part(&mut rb, &mc.box_unit, &mats.cream_wall, Vector3::new(0.0, 0.48 * s, 0.0), Vector3::new(0.08 * s, 0.85 * s, 0.45 * s), false);
            }
            PropKind::Cannonball => {
                add_part(&mut rb, &mc.sphere_12x6, &mats.steel_dark, Vector3::ZERO, Vector3::new(0.56 * s, 0.56 * s, 0.56 * s), true);
            }
            PropKind::GolfBall => {
                add_part(&mut rb, &mc.sphere_12x6, &mats.cream_wall, Vector3::ZERO, Vector3::new(0.56 * s, 0.56 * s, 0.56 * s), false);
            }
            PropKind::PottedPlant => {
                add_part(&mut rb, &mc.cyl_8, &mats.brick, Vector3::new(0.0, -0.18 * s, 0.0), Vector3::new(0.50 * s, 0.42 * s, 0.50 * s), true);
                add_part(&mut rb, &mc.sphere_12x6, &mats.foliage_apple, Vector3::new(0.0, 0.34 * s, 0.0), Vector3::new(0.72 * s, 0.65 * s, 0.72 * s), true);
            }
            PropKind::Instrument => {
                add_part(&mut rb, &mc.cyl_12, &mats.gold, Vector3::ZERO, Vector3::new(0.76 * s, 0.44 * s, 0.76 * s), true);
            }
            PropKind::Painting => {
                add_part(&mut rb, &mc.box_unit, &mats.gold, Vector3::ZERO, Vector3::new(1.1 * s, 1.3 * s, 0.12 * s), true);
            }
        }

        self.root.add_child(&rb);
        self.props.push(ChaosProp {
            body: rb,
            kind: sp.kind,
            landmark: sp.landmark,
            last_vel: Vector3::ZERO,
            impact_cooldown: 0.4,
            hoardable,
            label,
            stunt_label,
            points,
        });
    }

    /// Step spinners and active (awake) props, returning a borrowed scratch slice of stunt impacts.
    pub fn update(&mut self, dt: f32) -> &[ImpactEvent] {
        self.scratch_events.clear();

        for sp in &mut self.spinners {
            if sp.node.is_instance_valid() {
                sp.node.rotate(sp.axis, sp.speed * dt);
            }
        }

        for p in &mut self.props {
            if !p.body.is_instance_valid() || !p.body.is_inside_tree() || p.body.is_sleeping() {
                continue;
            }
            p.impact_cooldown = (p.impact_cooldown - dt).max(0.0);
            let vel = p.body.get_linear_velocity();
            let dv = (vel - p.last_vel).length();
            p.last_vel = vel;

            if dv > 5.8 && p.impact_cooldown <= 0.0 {
                p.impact_cooldown = 0.85;
                self.scratch_events.push(ImpactEvent {
                    landmark: p.landmark,
                    stunt: p.stunt_label,
                    points: p.points,
                    is_glass: matches!(p.kind, PropKind::GlassCase | PropKind::PottedPlant),
                    pos: p.body.get_global_position(),
                });
            }
        }
        &self.scratch_events
    }

    pub fn find_nearest_prop(&self, pos: Vector3, max_dist: f32) -> Option<(usize, &'static str, f32)> {
        let max_dist_sq = max_dist * max_dist;
        let mut best: Option<(usize, &'static str, f32)> = None;
        for (i, p) in self.props.iter().enumerate() {
            if !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            let d_sq = (p.body.get_global_position() - pos).length_squared();
            if d_sq <= max_dist_sq && best.map(|b| d_sq < b.2).unwrap_or(true) {
                best = Some((i, p.label, d_sq));
            }
        }
        best.map(|(i, label, d_sq)| (i, label, d_sq.sqrt()))
    }

    pub fn apply_radial_impulse(&mut self, center: Vector3, radius: f32, power: f32) -> usize {
        let radius_sq = radius * radius;
        let mut hit = 0;
        for p in &mut self.props {
            if !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            let diff = p.body.get_global_position() - center;
            let dist_sq = diff.length_squared();
            if dist_sq <= radius_sq {
                let dist = dist_sq.sqrt();
                let falloff = (1.0 - dist / radius).max(0.25);
                let dir = if dist > 0.05 { diff / dist } else { Vector3::UP };
                let imp = (dir + Vector3::new(0.0, 0.72, 0.0)).normalized()
                    * power
                    * falloff
                    * p.body.get_mass().clamp(0.6, 5.0);
                p.body.apply_central_impulse(imp);
                p.body.apply_torque_impulse(Vector3::new(3.5, 2.0, -4.0));
                hit += 1;
            }
        }
        hit
    }

    /// Drag held prop with spring-damped tether and check if it reached any Secret Hoard Den.
    pub fn pull_grabbed_prop(&mut self, idx: usize, anchor: Vector3) -> Option<(LandmarkId, &'static str)> {
        let p = self.props.get_mut(idx)?;
        let pos = p.body.get_global_position();
        let diff = anchor - pos;
        let vel = p.body.get_linear_velocity();
        let desired = diff * 14.0;
        p.body.set_linear_velocity(vel.lerp(desired, 0.35));

        if p.hoardable {
            for den in &self.hoard_dens {
                if (pos - den.pos).length_squared() < 2.2 * 2.2 {
                    let info = (den.landmark, p.label);
                    let mut removed = self.props.swap_remove(idx);
                    removed.body.queue_free();
                    return Some(info);
                }
            }
        }
        None
    }
}
