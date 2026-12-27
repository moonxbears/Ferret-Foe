//! Low-poly 3D wearable attachment builders for Pack 4B wearables (indices `125..150`:
//! last 5 Back + 10 Paws + 10 Hand wearables) (GDExtension bridge).
//!
//! Every attachment mesh and material is sourced exclusively from [`MeshCache`] and
//! [`MaterialPalette`] via [`add_part`] (zero inline materials or procedural meshes,
//! zero panicking unwraps, and zero ignored return bindings).

use crate::player::gear::visuals::add_part;
use crate::world::materials::MaterialPalette;
use crate::world::mesh_cache::MeshCache;
use godot::classes::Node3D;
use godot::prelude::*;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

// ---------------------------------------------------------------------------
// Back Slot Builders (Last 5 — indices 125..130) — attached to `rig.back_socket`
// ---------------------------------------------------------------------------

/// Build the auto-aim `PaintballSentryPack` returning `(root, sentry_turret_pivot)`.
pub(super) fn build_paintball_sentry_pack_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearPaintballSentryPack");

    // Compact dark-steel tripod mount folded neatly onto the back harness.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.03, 0.03),
        Vector3::ZERO,
        Vector3::new(0.28, 0.24, 0.08),
        true,
    );
    for (sx, rz) in [(-0.12_f32, -0.34_f32), (0.0, 0.0), (0.12, 0.34)] {
        add_part(
            &mut root,
            &mesh_cache.cyl_8,
            &mats.steel,
            Vector3::new(sx, -0.055, -0.055),
            Vector3::new(0.18, 0.0, rz),
            Vector3::new(0.032, 0.26, 0.032),
            true,
        );
    }
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.hard_hat_yellow,
        Vector3::new(0.0, 0.115, -0.055),
        Vector3::ZERO,
        Vector3::new(0.13, 0.072, 0.13),
        false,
    );
    // Animated swiveling paintball turret head + chrome barrel + neon rainbow hopper globe!
    let mut turret = Node3D::new_alloc();
    turret.set_name("PaintballSentryTurretPivot");
    turret.set_position(Vector3::new(0.0, 0.195, -0.055));
    add_part(
        &mut turret,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.0, 0.02),
        Vector3::ZERO,
        Vector3::new(0.145, 0.115, 0.22),
        true,
    );
    add_part(
        &mut turret,
        &mesh_cache.cyl_12,
        &mats.mirror_chrome,
        Vector3::new(0.0, 0.0, 0.215),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.048, 0.24, 0.048),
        true,
    );
    add_part(
        &mut turret,
        &mesh_cache.torus_12x6,
        &mats.shopper_pink,
        Vector3::new(0.0, 0.0, 0.325),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.068, 0.052, 0.068),
        false,
    );
    // Glowing green optical auto-aim sensor eye on the right flank.
    add_part(
        &mut turret,
        &mesh_cache.sphere_12x6,
        &mats.glow_mushroom_cyan,
        Vector3::new(0.082, 0.015, 0.085),
        Vector3::ZERO,
        Vector3::splat(0.046),
        false,
    );
    // Translucent neon paintball hopper perched atop the breech packed with rainbow balls!
    add_part(
        &mut turret,
        &mesh_cache.sphere_16x8,
        &mats.glass_dome,
        Vector3::new(0.0, 0.135, -0.02),
        Vector3::ZERO,
        Vector3::new(0.175, 0.155, 0.185),
        false,
    );
    for (bx, by, bz, idx) in [
        (-0.036_f32, 0.125_f32, 0.015_f32, 0usize),
        (0.038, 0.130, 0.010, 1),
        (0.0, 0.152, -0.045, 2),
        (0.008, 0.112, -0.042, 3),
    ] {
        let ball_mat = match idx {
            0 => &mats.shopper_pink,
            1 => &mats.crystal_cyan,
            2 => &mats.skate_yellow,
            _ => &mats.foliage_meadow,
        };
        add_part(
            &mut turret,
            &mesh_cache.sphere_12x6,
            ball_mat,
            Vector3::new(bx, by, bz),
            Vector3::ZERO,
            Vector3::splat(0.056),
            false,
        );
    }
    root.add_child(&turret);
    (root, turret)
}

/// Build the daredevil red-white-blue `StuntRampPack` folding booster launch wedge.
pub(super) fn build_stunt_ramp_pack_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearStuntRampPack");

    // Steel fold-hinge harness frame against the back.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.04, 0.025),
        Vector3::ZERO,
        Vector3::new(0.34, 0.36, 0.06),
        true,
    );
    // Bold angled daredevil launch wedge body in crisp red-white-blue stunt stripes!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.cup_red,
        Vector3::new(-0.105, 0.06, -0.075),
        Vector3::new(0.42, 0.0, 0.0),
        Vector3::new(0.11, 0.42, 0.065),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.porcelain_white,
        Vector3::new(0.0, 0.06, -0.075),
        Vector3::new(0.42, 0.0, 0.0),
        Vector3::new(0.105, 0.42, 0.068),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.trampoline_blue,
        Vector3::new(0.105, 0.06, -0.075),
        Vector3::new(0.42, 0.0, 0.0),
        Vector3::new(0.11, 0.42, 0.065),
        true,
    );
    // Side triangular truss support rails & chrome fold hinges.
    for side in [-0.168_f32, 0.168] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.steel_dark,
            Vector3::new(side, -0.02, -0.06),
            Vector3::ZERO,
            Vector3::new(0.028, 0.24, 0.19),
            true,
        );
        add_part(
            &mut root,
            &mesh_cache.cyl_8,
            &mats.mirror_chrome,
            Vector3::new(side * 1.06, 0.06, -0.085),
            Vector3::new(0.0, 0.0, FRAC_PI_2),
            Vector3::new(0.056, 0.032, 0.056),
            false,
        );
    }
    // Glowing cyan turbo-boost chevrons & golden daredevil star badge along the center stripe!
    for cy in [-0.035_f32, 0.085] {
        for side in [-1.0_f32, 1.0_f32] {
            add_part(
                &mut root,
                &mesh_cache.box_unit,
                &mats.crystal_cyan,
                Vector3::new(side * 0.034, cy, -0.115 - cy * 0.44),
                Vector3::new(0.42, 0.0, side * 0.68),
                Vector3::new(0.024, 0.088, 0.014),
                false,
            );
        }
    }
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.gold,
        Vector3::new(0.0, 0.185, -0.162),
        Vector3::ZERO,
        Vector3::new(0.068, 0.068, 0.026),
        false,
    );
    root
}

/// Build the inflatable 4-turret `BouncyCastlePack` returning `(root, castle_bounce_pivot)`.
pub(super) fn build_bouncy_castle_pack_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearBouncyCastlePack");

    // Strap plate against the ferret's back.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.04, 0.04),
        Vector3::ZERO,
        Vector3::new(0.28, 0.22, 0.06),
        false,
    );
    // Animated gently puffing miniature 4-turret colorful inflatable bouncy castle!
    let mut castle = Node3D::new_alloc();
    castle.set_name("BouncyCastlePadPivot");
    castle.set_position(Vector3::new(0.0, 0.05, -0.075));
    // Puffed bright-blue inflatable cushion mattress base & yellow bouncy arch door.
    add_part(
        &mut castle,
        &mesh_cache.box_unit,
        &mats.trampoline_blue,
        Vector3::new(0.0, -0.055, 0.0),
        Vector3::ZERO,
        Vector3::new(0.36, 0.125, 0.24),
        true,
    );
    add_part(
        &mut castle,
        &mesh_cache.box_unit,
        &mats.cup_red,
        Vector3::new(0.0, 0.055, 0.0),
        Vector3::ZERO,
        Vector3::new(0.30, 0.145, 0.20),
        true,
    );
    add_part(
        &mut castle,
        &mesh_cache.sphere_12x6,
        &mats.skate_yellow,
        Vector3::new(0.0, 0.032, -0.105),
        Vector3::ZERO,
        Vector3::new(0.115, 0.135, 0.042),
        false,
    );
    // 4 unmistakable colorful corner castle turret pillars crowned with pointed flags!
    for (idx, (tx, tz)) in [
        (-0.155_f32, -0.095_f32),
        (0.155, -0.095),
        (-0.155, 0.085),
        (0.155, 0.085),
    ]
    .iter()
    .enumerate()
    {
        let spire_mat = match idx % 4 {
            0 => &mats.skate_yellow,
            1 => &mats.shopper_pink,
            2 => &mats.foliage_meadow,
            _ => &mats.crystal_cyan,
        };
        add_part(
            &mut castle,
            &mesh_cache.cyl_12,
            &mats.trampoline_blue,
            Vector3::new(*tx, 0.075, *tz),
            Vector3::ZERO,
            Vector3::new(0.088, 0.24, 0.088),
            true,
        );
        add_part(
            &mut castle,
            &mesh_cache.cone_10,
            spire_mat,
            Vector3::new(*tx, 0.245, *tz),
            Vector3::ZERO,
            Vector3::new(0.105, 0.125, 0.105),
            true,
        );
    }
    root.add_child(&castle);
    (root, castle)
}

/// Build the blinking smiley `HotPotatoBombPack` returning `(root, bomb_spark_pivot)`.
pub(super) fn build_hot_potato_bomb_pack_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearHotPotatoBombPack");

    // Steel basket cradle holding the oversized red-gold disco hot-potato bomb!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.04, 0.035),
        Vector3::ZERO,
        Vector3::new(0.28, 0.24, 0.07),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.collar_silver,
        Vector3::new(0.0, 0.05, -0.075),
        Vector3::ZERO,
        Vector3::new(0.36, 0.14, 0.36),
        false,
    );
    // Glossy red hot-potato bomb sphere with gleaming golden disco equator & brass fuse cap!
    add_part(
        &mut root,
        &mesh_cache.sphere_16x8,
        &mats.jetpack_red,
        Vector3::new(0.0, 0.06, -0.085),
        Vector3::ZERO,
        Vector3::splat(0.34),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.gold,
        Vector3::new(0.0, 0.06, -0.085),
        Vector3::new(0.32, 0.0, 0.24),
        Vector3::new(0.35, 0.08, 0.35),
        false,
    );
    // Mischievous cartoon smiley face on the outward (-Z) face of the bomb!
    for side in [-0.058_f32, 0.058] {
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.eye_white,
            Vector3::new(side, 0.105, -0.242),
            Vector3::ZERO,
            Vector3::splat(0.054),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.eye_black,
            Vector3::new(side, 0.105, -0.264),
            Vector3::ZERO,
            Vector3::splat(0.026),
            false,
        );
    }
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.hoard_glow,
        Vector3::new(0.0, 0.032, -0.248),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.115, 0.045, 0.062),
        false,
    );
    // Brass fuse collar & curving rope fuse topped with an animated crackling spark star!
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.brass_trim,
        Vector3::new(0.0, 0.235, -0.085),
        Vector3::ZERO,
        Vector3::new(0.092, 0.052, 0.092),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.straw_hat,
        Vector3::new(0.024, 0.305, -0.098),
        Vector3::new(-0.28, 0.0, -0.35),
        Vector3::new(0.024, 0.13, 0.024),
        false,
    );
    let mut spark = Node3D::new_alloc();
    spark.set_name("HotPotatoSparkPivot");
    spark.set_position(Vector3::new(0.052, 0.365, -0.118));
    add_part(
        &mut spark,
        &mesh_cache.sphere_12x6,
        &mats.lamp_glow,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::splat(0.072),
        false,
    );
    for rot_z in [0.0_f32, FRAC_PI_4, FRAC_PI_2, -FRAC_PI_4] {
        add_part(
            &mut spark,
            &mesh_cache.box_unit,
            &mats.glow_mushroom_amber,
            Vector3::ZERO,
            Vector3::new(0.0, 0.0, rot_z),
            Vector3::new(0.145, 0.020, 0.020),
            false,
        );
    }
    root.add_child(&spark);
    (root, spark)
}

/// Build the twin-barrel electromagnetic `RailCannonPack` returning `(root, rail_coil_pivot)`.
pub(super) fn build_rail_cannon_pack_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearRailCannonPack");

    // Heavy titanium reactor spine housing strapped cleanly to the back.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.06, -0.035),
        Vector3::ZERO,
        Vector3::new(0.32, 0.34, 0.16),
        true,
    );
    // Twin towering brushed-silver electromagnetic rail barrels flanking the shoulders!
    for side in [-0.145_f32, 0.145] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.mirror_chrome,
            Vector3::new(side, 0.24, -0.055),
            Vector3::new(0.16, 0.0, 0.0),
            Vector3::new(0.062, 0.56, 0.088),
            true,
        );
        // Glowing blue inner accelerator rail track + copper electromagnetic coil rings!
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.crystal_cyan,
            Vector3::new(side * 0.78, 0.26, -0.052),
            Vector3::new(0.16, 0.0, 0.0),
            Vector3::new(0.022, 0.48, 0.038),
            false,
        );
        for cy in [0.14_f32, 0.28, 0.42] {
            add_part(
                &mut root,
                &mesh_cache.torus_12x6,
                &mats.brass_trim,
                Vector3::new(side, cy, -0.055 + (cy - 0.24) * 0.16),
                Vector3::new(0.16, 0.0, 0.0),
                Vector3::new(0.115, 0.055, 0.115),
                false,
            );
        }
    }
    // Animated pulsing central capacitor core & electric plasma arc spanning the rails!
    let mut coil = Node3D::new_alloc();
    coil.set_name("RailCannonCoilPivot");
    coil.set_position(Vector3::new(0.0, 0.10, -0.125));
    add_part(
        &mut coil,
        &mesh_cache.sphere_12x6,
        &mats.crystal_cyan,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::splat(0.145),
        false,
    );
    add_part(
        &mut coil,
        &mesh_cache.torus_12x6,
        &mats.glow_mushroom_cyan,
        Vector3::ZERO,
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.22, 0.075, 0.22),
        false,
    );
    add_part(
        &mut coil,
        &mesh_cache.box_unit,
        &mats.lamp_glow,
        Vector3::new(0.0, 0.30, 0.095),
        Vector3::ZERO,
        Vector3::new(0.24, 0.022, 0.022),
        false,
    );
    root.add_child(&coil);
    (root, coil)
}

// ---------------------------------------------------------------------------
// Paws Slot Builders (10 — indices 130..140) — attached to all 4 `rig.paw_sockets`
// ---------------------------------------------------------------------------

/// Build one crisp white `IceRinkBlades` figure-skate boot with gleaming silver blade & toe-pick.
pub(super) fn build_ice_rink_blade_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearIceRinkBlade");

    // Glossy porcelain-white figure-skate boot upper + soft pastel-blue ankle fur collar!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.porcelain_white,
        Vector3::new(0.0, 0.088, 0.036),
        Vector3::ZERO,
        Vector3::new(0.118, 0.086, 0.215),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.porcelain_white,
        Vector3::new(0.0, 0.145, -0.004),
        Vector3::ZERO,
        Vector3::new(0.112, 0.105, 0.118),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.pastel_blue,
        Vector3::new(0.0, 0.192, -0.004),
        Vector3::ZERO,
        Vector3::new(0.125, 0.068, 0.125),
        false,
    );
    // Wooden sole plate + front/rear silver blade stanchions + razor-sharp mirror-chrome ice blade!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.wood_plank,
        Vector3::new(0.0, 0.042, 0.036),
        Vector3::ZERO,
        Vector3::new(0.116, 0.020, 0.220),
        false,
    );
    for sz in [-0.042_f32, 0.095] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.collar_silver,
            Vector3::new(0.0, 0.020, sz),
            Vector3::ZERO,
            Vector3::new(0.024, 0.036, 0.034),
            false,
        );
    }
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.mirror_chrome,
        Vector3::new(0.0, 0.002, 0.044),
        Vector3::ZERO,
        Vector3::new(0.018, 0.028, 0.285),
        true,
    );
    // Gleaming icy-cyan frost glint along the blade runner & upturned front toe-pick!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.crystal_cyan,
        Vector3::new(0.0, -0.010, 0.044),
        Vector3::ZERO,
        Vector3::new(0.012, 0.010, 0.275),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.cone_10,
        &mats.mirror_chrome,
        Vector3::new(0.0, 0.022, 0.188),
        Vector3::new(0.65, 0.0, 0.0),
        Vector3::new(0.022, 0.048, 0.028),
        false,
    );
    root
}

/// Build one bright red rubber `SuctionOctoPaws` pinball-plunger suction-cup octo-pad.
pub(super) fn build_suction_octo_paw_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearSuctionOctoPaw");

    // Flared bright-red rubber suction plunger bell gripping the ground!
    add_part(
        &mut root,
        &mesh_cache.cone_10,
        &mats.cup_red,
        Vector3::new(0.0, 0.042, 0.032),
        Vector3::ZERO,
        Vector3::new(0.215, 0.095, 0.235),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.jetpack_red,
        Vector3::new(0.0, 0.008, 0.032),
        Vector3::ZERO,
        Vector3::new(0.218, 0.072, 0.238),
        true,
    );
    // Pink octopus ankle collar studded with 4 cute sticky white-rimmed side suction cups!
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.shopper_pink,
        Vector3::new(0.0, 0.108, 0.012),
        Vector3::ZERO,
        Vector3::new(0.128, 0.095, 0.128),
        true,
    );
    for i in 0..4 {
        let ang = (i as f32 / 4.0) * TAU + FRAC_PI_4;
        let sx = ang.sin() * 0.088;
        let sz = 0.030 + ang.cos() * 0.092;
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.porcelain_white,
            Vector3::new(sx, 0.048, sz),
            Vector3::ZERO,
            Vector3::splat(0.048),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.shopper_pink,
            Vector3::new(sx * 1.15, 0.048, 0.030 + ang.cos() * 0.105),
            Vector3::ZERO,
            Vector3::splat(0.028),
            false,
        );
    }
    root
}

/// Build one woven desert `QuicksandSandals` flip-flop paired with a mini hourglass sand cuff!
pub(super) fn build_quicksand_sandal_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearQuicksandSandal");

    // Woven tan straw flip-flop sandal sole + wooden V-thong straps & brass toe stud!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.straw_hat,
        Vector3::new(0.0, 0.015, 0.042),
        Vector3::ZERO,
        Vector3::new(0.145, 0.028, 0.255),
        true,
    );
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.wood_plank,
            Vector3::new(side * 0.038, 0.042, 0.092),
            Vector3::new(0.28, -side * 0.45, 0.0),
            Vector3::new(0.026, 0.018, 0.125),
            false,
        );
    }
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.gold,
        Vector3::new(0.0, 0.044, 0.142),
        Vector3::ZERO,
        Vector3::splat(0.030),
        false,
    );
    // Brass ankle cuff carrying a charming miniature glass desert hourglass filled with golden sand!
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.brass_trim,
        Vector3::new(0.0, 0.105, -0.004),
        Vector3::ZERO,
        Vector3::new(0.132, 0.068, 0.132),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.glass_dome,
        Vector3::new(0.088, 0.108, 0.010),
        Vector3::ZERO,
        Vector3::new(0.056, 0.105, 0.056),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.cone_10,
        &mats.hoard_glow,
        Vector3::new(0.088, 0.082, 0.010),
        Vector3::ZERO,
        Vector3::new(0.044, 0.042, 0.044),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.cone_10,
        &mats.hay_gold,
        Vector3::new(0.088, 0.134, 0.010),
        Vector3::new(PI, 0.0, 0.0),
        Vector3::new(0.042, 0.038, 0.042),
        false,
    );
    for hy in [0.054_f32, 0.162] {
        add_part(
            &mut root,
            &mesh_cache.cyl_8,
            &mats.gold,
            Vector3::new(0.088, hy, 0.010),
            Vector3::ZERO,
            Vector3::new(0.068, 0.014, 0.068),
            false,
        );
    }
    root
}

/// Build one chunky fuzzy neon-green/magenta `VelcroStackSocks` grip-strap paw sock!
pub(super) fn build_velcro_stack_sock_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearVelcroStackSock");

    // Chunky fuzzy neon-green knit sock foot & ribbed ankle tube!
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.foliage_meadow,
        Vector3::new(0.0, 0.052, 0.045),
        Vector3::ZERO,
        Vector3::new(0.148, 0.095, 0.235),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.foliage_meadow,
        Vector3::new(0.0, 0.135, -0.004),
        Vector3::ZERO,
        Vector3::new(0.128, 0.145, 0.128),
        true,
    );
    // Bold bright magenta-pink & amethyst fuzzy velcro cross-straps + sticky rubber sole bumps!
    for (sz, strap_mat) in [
        (0.032_f32, &mats.shopper_pink),
        (0.105, &mats.crystal_amethyst),
    ] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            strap_mat,
            Vector3::new(0.0, 0.078, sz),
            Vector3::ZERO,
            Vector3::new(0.158, 0.036, 0.046),
            true,
        );
    }
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.shopper_pink,
        Vector3::new(0.0, 0.185, -0.004),
        Vector3::ZERO,
        Vector3::new(0.138, 0.072, 0.138),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.skate_yellow,
        Vector3::new(0.0, 0.145, -0.004),
        Vector3::ZERO,
        Vector3::new(0.136, 0.058, 0.136),
        false,
    );
    // Sticky purple hook-and-loop grip sole plate.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.musician_purple,
        Vector3::new(0.0, 0.010, 0.045),
        Vector3::ZERO,
        Vector3::new(0.142, 0.022, 0.230),
        false,
    );
    root
}

/// Build one charred obsidian `MeteorCraterBoots` heavy space-rock boot with glowing magma vents!
pub(super) fn build_meteor_crater_boot_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearMeteorCraterBoot");

    // Heavy charred volcanic-obsidian boot armor & craggy meteor toe-cap.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.cave_rock_dark,
        Vector3::new(0.0, 0.068, 0.038),
        Vector3::ZERO,
        Vector3::new(0.158, 0.105, 0.245),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.steel_dark,
        Vector3::new(0.0, 0.138, -0.004),
        Vector3::ZERO,
        Vector3::new(0.138, 0.105, 0.138),
        true,
    );
    // Glowing molten orange-amber magma vents ringing the sole & cracking across the toe!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.glow_mushroom_amber,
        Vector3::new(0.0, 0.014, 0.042),
        Vector3::ZERO,
        Vector3::new(0.168, 0.026, 0.258),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.ancient_relic_gold,
        Vector3::new(0.0, 0.072, 0.162),
        Vector3::new(0.0, 0.0, 0.32),
        Vector3::new(0.105, 0.024, 0.016),
        false,
    );
    // Rear glowing meteor dive-thruster exhaust nozzles on the heel (-Z)!
    for side in [-0.042_f32, 0.042] {
        add_part(
            &mut root,
            &mesh_cache.cone_10,
            &mats.steel_dark,
            Vector3::new(side, 0.078, -0.095),
            Vector3::new(-FRAC_PI_2 - 0.25, 0.0, 0.0),
            Vector3::new(0.056, 0.075, 0.056),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.glow_mushroom_amber,
            Vector3::new(side, 0.072, -0.125),
            Vector3::ZERO,
            Vector3::splat(0.042),
            false,
        );
    }
    root
}

/// Build one dapper black-and-white spatted `TapDanceOxfords` shoe with shiny brass toe/heel taps!
pub(super) fn build_tap_dance_oxford_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearTapDanceOxford");

    // Glossy patent-black dress Oxford sole, toe box & rear heel counter!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.eye_black,
        Vector3::new(0.0, 0.045, 0.042),
        Vector3::ZERO,
        Vector3::new(0.124, 0.068, 0.235),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.eye_black,
        Vector3::new(0.0, 0.052, 0.145),
        Vector3::ZERO,
        Vector3::new(0.118, 0.072, 0.092),
        true,
    );
    // Crisp glossy white vintage jazz-spats saddle covering the instep & ankle + gold side buttons!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.porcelain_white,
        Vector3::new(0.0, 0.088, 0.032),
        Vector3::ZERO,
        Vector3::new(0.132, 0.074, 0.132),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.porcelain_white,
        Vector3::new(0.0, 0.138, -0.004),
        Vector3::ZERO,
        Vector3::new(0.114, 0.076, 0.114),
        false,
    );
    for by in [0.092_f32, 0.128] {
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.gold,
            Vector3::new(0.068, by, 0.032),
            Vector3::ZERO,
            Vector3::splat(0.022),
            false,
        );
    }
    // Gleaming brass & chrome metal tap-dance plates riveted under the toe and heel!
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.gold,
        Vector3::new(0.0, 0.008, 0.138),
        Vector3::ZERO,
        Vector3::new(0.116, 0.018, 0.088),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.mirror_chrome,
        Vector3::new(0.0, 0.008, -0.038),
        Vector3::ZERO,
        Vector3::new(0.105, 0.020, 0.078),
        false,
    );
    root
}

/// Build one neon rail-clamping `CoasterLoopSkates` roller-coaster skate with side guide wheels!
pub(super) fn build_coaster_loop_skate_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearCoasterLoopSkate");

    // Sleek dark-navy track boot wrapped in glowing neon-pink & electric-cyan coaster trim!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.captain_navy,
        Vector3::new(0.0, 0.074, 0.036),
        Vector3::ZERO,
        Vector3::new(0.128, 0.086, 0.220),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.shopper_pink,
        Vector3::new(0.0, 0.115, 0.036),
        Vector3::ZERO,
        Vector3::new(0.136, 0.024, 0.228),
        false,
    );
    // Steel track-rail clamp chassis underneath + glowing cyan track lock strip!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.022, 0.036),
        Vector3::ZERO,
        Vector3::new(0.165, 0.030, 0.245),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.crystal_cyan,
        Vector3::new(0.0, 0.004, 0.036),
        Vector3::ZERO,
        Vector3::new(0.068, 0.014, 0.240),
        false,
    );
    // 4 chunky glowing neon coaster side guide-wheels hugging the outer flanks!
    for side in [-0.095_f32, 0.095] {
        for wz in [-0.042_f32, 0.112] {
            add_part(
                &mut root,
                &mesh_cache.cyl_12,
                &mats.crystal_amethyst,
                Vector3::new(side, 0.026, wz),
                Vector3::new(0.0, 0.0, FRAC_PI_2),
                Vector3::new(0.068, 0.034, 0.068),
                false,
            );
            add_part(
                &mut root,
                &mesh_cache.sphere_12x6,
                &mats.hoard_glow,
                Vector3::new(side * 1.16, 0.026, wz),
                Vector3::ZERO,
                Vector3::splat(0.026),
                false,
            );
        }
    }
    root
}

/// Build one red-and-gold `CircusStiltPaws` returning `(root, stilt_peg_pivot)`.
pub(super) fn build_circus_stilt_paw_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearCircusStiltPaw");

    // Crimson & gold circus boot stirrup and ankle harness strapped onto the paw.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.cup_red,
        Vector3::new(0.0, 0.048, 0.032),
        Vector3::ZERO,
        Vector3::new(0.145, 0.056, 0.215),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.gold,
        Vector3::new(0.0, 0.105, 0.002),
        Vector3::ZERO,
        Vector3::new(0.142, 0.072, 0.142),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.gold,
        Vector3::new(0.0, 0.015, 0.028),
        Vector3::ZERO,
        Vector3::new(0.095, 0.036, 0.095),
        false,
    );
    // Animated red-and-gold striped telescoping circus stilt peg extending cleanly downward!
    let mut peg = Node3D::new_alloc();
    peg.set_name("CircusStiltPegPivot");
    peg.set_position(Vector3::new(0.0, 0.0, 0.028));
    add_part(
        &mut peg,
        &mesh_cache.cyl_12,
        &mats.lighthouse_stripe,
        Vector3::new(0.0, -0.095, 0.0),
        Vector3::ZERO,
        Vector3::new(0.064, 0.19, 0.064),
        true,
    );
    add_part(
        &mut peg,
        &mesh_cache.torus_12x6,
        &mats.gold,
        Vector3::new(0.0, -0.115, 0.0),
        Vector3::ZERO,
        Vector3::new(0.078, 0.045, 0.078),
        false,
    );
    add_part(
        &mut peg,
        &mesh_cache.cyl_12,
        &mats.cup_red,
        Vector3::new(0.0, -0.205, 0.0),
        Vector3::ZERO,
        Vector3::new(0.048, 0.095, 0.048),
        true,
    );
    add_part(
        &mut peg,
        &mesh_cache.sphere_12x6,
        &mats.eye_black,
        Vector3::new(0.0, -0.255, 0.0),
        Vector3::ZERO,
        Vector3::new(0.072, 0.044, 0.072),
        false,
    );
    root.add_child(&peg);
    (root, peg)
}

/// Build one oversized arcade `PinballFlipperShoes` wedge canted cleanly by left/right `paw_idx`.
pub(super) fn build_pinball_flipper_shoe_node(
    paw_idx: usize,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearPinballFlipperShoe");
    let side = if paw_idx.is_multiple_of(2) {
        1.0_f32
    } else {
        -1.0_f32
    };

    // Gleaming chrome flipper pivot dome sitting over the ankle!
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.mirror_chrome,
        Vector3::new(0.0, 0.075, 0.008),
        Vector3::ZERO,
        Vector3::new(0.145, 0.095, 0.145),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.hoard_glow,
        Vector3::new(0.0, 0.125, 0.008),
        Vector3::ZERO,
        Vector3::new(0.095, 0.042, 0.095),
        false,
    );
    // Oversized tapered neon-blue & red-rubber arcade pinball flipper wedge extending forward!
    let yaw = -side * 0.18;
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.trampoline_blue,
        Vector3::new(-side * 0.022, 0.036, 0.135),
        Vector3::new(0.0, yaw, 0.0),
        Vector3::new(0.135, 0.056, 0.285),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.cup_red,
        Vector3::new(-side * 0.022, 0.036, 0.135),
        Vector3::new(0.0, yaw, 0.0),
        Vector3::new(0.165, 0.095, 0.315),
        false,
    );
    // Glowing cyan arcade flipper tip & golden power-stripe arrow!
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.crystal_cyan,
        Vector3::new(-side * 0.048, 0.036, 0.275),
        Vector3::ZERO,
        Vector3::new(0.082, 0.054, 0.082),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.skate_yellow,
        Vector3::new(-side * 0.022, 0.068, 0.138),
        Vector3::new(0.0, yaw, 0.0),
        Vector3::new(0.042, 0.012, 0.215),
        false,
    );
    root
}

/// Build one translucent cyan `BubbleElevatorBoots` hydro-thruster bubble-cuff boot!
pub(super) fn build_bubble_elevator_boot_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearBubbleElevatorBoot");

    // Crisp white hydro-suit boot & glowing underside cyan water-jet ring!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.porcelain_white,
        Vector3::new(0.0, 0.058, 0.036),
        Vector3::ZERO,
        Vector3::new(0.125, 0.084, 0.205),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.crystal_cyan,
        Vector3::new(0.0, 0.014, 0.036),
        Vector3::ZERO,
        Vector3::new(0.168, 0.072, 0.225),
        false,
    );
    // Translucent glossy cyan hydro-tube glass cuff encircling the ankle!
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.glass_dome,
        Vector3::new(0.0, 0.125, 0.008),
        Vector3::ZERO,
        Vector3::new(0.175, 0.135, 0.175),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.trampoline_blue,
        Vector3::new(0.0, 0.192, 0.008),
        Vector3::ZERO,
        Vector3::new(0.182, 0.055, 0.182),
        false,
    );
    // 5 sparkling ascending water bubbles clinging around the translucent hydro-cuff!
    for i in 0..5 {
        let ang = (i as f32 / 5.0) * TAU;
        let b_mat = if i % 2 == 0 {
            &mats.space_glass
        } else {
            &mats.crystal_cyan
        };
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            b_mat,
            Vector3::new(
                ang.sin() * 0.095,
                0.085 + (i as f32) * 0.022,
                0.015 + ang.cos() * 0.095,
            ),
            Vector3::ZERO,
            Vector3::splat(0.052),
            false,
        );
    }
    root
}

// ---------------------------------------------------------------------------
// Hand Slot Builders (10 — indices 140..150) — attached to `rig.hand_socket`
// ---------------------------------------------------------------------------

/// Build the curved fiberglass `AnglerFishingRod` returning `(root, bobber_pivot)`.
pub(super) fn build_angler_fishing_rod_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearAnglerFishingRod");

    // Cork fishing-rod handle & shiny side-mounted brass spinning reel!
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.wood_plank,
        Vector3::new(0.0, 0.0, 0.12),
        Vector3::new(FRAC_PI_2 - 0.18, 0.0, 0.0),
        Vector3::new(0.056, 0.24, 0.056),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.gold,
        Vector3::new(0.058, -0.028, 0.17),
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(0.095, 0.056, 0.095),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.brass_trim,
        Vector3::new(0.095, -0.028, 0.17),
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(0.022, 0.048, 0.022),
        false,
    );
    // Graceful 2-stage bowed blue fiberglass rod arching forward along `+Z` with chrome line guides!
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.trampoline_blue,
        Vector3::new(0.0, 0.082, 0.39),
        Vector3::new(FRAC_PI_2 - 0.36, 0.0, 0.0),
        Vector3::new(0.032, 0.36, 0.032),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.collar_silver,
        Vector3::new(0.0, 0.155, 0.68),
        Vector3::new(FRAC_PI_2 - 0.10, 0.0, 0.0),
        Vector3::new(0.020, 0.30, 0.020),
        true,
    );
    for (gy, gz) in [(0.068_f32, 0.40_f32), (0.125, 0.56), (0.158, 0.74)] {
        add_part(
            &mut root,
            &mesh_cache.torus_12x6,
            &mats.gold,
            Vector3::new(0.0, gy - 0.018, gz),
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::new(0.034, 0.022, 0.034),
            false,
        );
    }
    // Animated swinging fishing line & iconic glossy red-and-white round bobber!
    let mut bobber = Node3D::new_alloc();
    bobber.set_name("AnglerBobberPivot");
    bobber.set_position(Vector3::new(0.0, 0.165, 0.82));
    add_part(
        &mut bobber,
        &mesh_cache.cyl_8,
        &mats.cup_white,
        Vector3::new(0.0, -0.105, 0.0),
        Vector3::ZERO,
        Vector3::new(0.010, 0.21, 0.010),
        false,
    );
    add_part(
        &mut bobber,
        &mesh_cache.sphere_12x6,
        &mats.cup_red,
        Vector3::new(0.0, -0.215, 0.0),
        Vector3::ZERO,
        Vector3::new(0.115, 0.072, 0.115),
        true,
    );
    add_part(
        &mut bobber,
        &mesh_cache.sphere_12x6,
        &mats.porcelain_white,
        Vector3::new(0.0, -0.245, 0.0),
        Vector3::ZERO,
        Vector3::new(0.112, 0.072, 0.112),
        true,
    );
    root.add_child(&bobber);
    (root, bobber)
}

/// Build the yellow gantry `WreckingBallCrane` returning `(root, wrecking_pendulum_pivot)`.
pub(super) fn build_wrecking_ball_crane_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearWreckingBallCrane");

    // Dark-steel grip & bright safety-yellow miniature steel lattice crane boom!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, -0.02, 0.12),
        Vector3::ZERO,
        Vector3::new(0.088, 0.088, 0.20),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.hard_hat_yellow,
        Vector3::new(0.0, 0.105, 0.39),
        Vector3::new(-0.34, 0.0, 0.0),
        Vector3::new(0.095, 0.088, 0.52),
        true,
    );
    // Dark diagonal gantry truss ribs along the yellow crane boom.
    for tz in [0.24_f32, 0.36, 0.48] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.steel_dark,
            Vector3::new(0.0, 0.055 + (tz - 0.24) * 0.35, tz),
            Vector3::new(0.45, 0.0, 0.0),
            Vector3::new(0.105, 0.024, 0.095),
            false,
        );
    }
    // Chrome pulley sheave wheel at the crane boom tip.
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.mirror_chrome,
        Vector3::new(0.0, 0.185, 0.62),
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(0.082, 0.052, 0.082),
        false,
    );
    // Animated swinging steel chain & black-and-yellow striped wrecking ball pendulum!
    let mut pendulum = Node3D::new_alloc();
    pendulum.set_name("WreckingBallPendulumPivot");
    pendulum.set_position(Vector3::new(0.0, 0.185, 0.62));
    add_part(
        &mut pendulum,
        &mesh_cache.cyl_8,
        &mats.collar_silver,
        Vector3::new(0.0, -0.135, 0.0),
        Vector3::ZERO,
        Vector3::new(0.022, 0.27, 0.022),
        false,
    );
    add_part(
        &mut pendulum,
        &mesh_cache.sphere_16x8,
        &mats.steel_dark,
        Vector3::new(0.0, -0.32, 0.0),
        Vector3::ZERO,
        Vector3::splat(0.245),
        true,
    );
    add_part(
        &mut pendulum,
        &mesh_cache.torus_12x6,
        &mats.hard_hat_yellow,
        Vector3::new(0.0, -0.32, 0.0),
        Vector3::new(0.42, 0.0, 0.32),
        Vector3::new(0.255, 0.075, 0.255),
        false,
    );
    add_part(
        &mut pendulum,
        &mesh_cache.torus_12x6,
        &mats.hard_hat_yellow,
        Vector3::new(0.0, -0.32, 0.0),
        Vector3::new(-0.42, 0.0, -0.32),
        Vector3::new(0.255, 0.075, 0.255),
        false,
    );
    root.add_child(&pendulum);
    (root, pendulum)
}

/// Build the glowing neon `CometYoYo` returning `(root, yoyo_disc_pivot)`.
pub(super) fn build_comet_yoyo_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearCometYoYo");

    // White finger loop + taut luminous cyan yo-yo string extending forward along `+Z`!
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.cup_white,
        Vector3::new(0.0, 0.0, 0.08),
        Vector3::ZERO,
        Vector3::new(0.078, 0.036, 0.078),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.crystal_cyan,
        Vector3::new(0.0, -0.04, 0.24),
        Vector3::new(FRAC_PI_2 + 0.26, 0.0, 0.0),
        Vector3::new(0.014, 0.34, 0.014),
        false,
    );
    // Animated swinging & high-RPM spinning neon magenta-cyan butterfly twin-disc yo-yo!
    let mut yoyo = Node3D::new_alloc();
    yoyo.set_name("CometYoYoDiscPivot");
    yoyo.set_position(Vector3::new(0.0, -0.09, 0.42));
    // Glowing golden center axle bearing.
    add_part(
        &mut yoyo,
        &mesh_cache.cyl_12,
        &mats.hoard_glow,
        Vector3::ZERO,
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(0.085, 0.088, 0.085),
        false,
    );
    // Twin sculpted neon magenta & amethyst butterfly yo-yo discs + glowing cyan star side caps!
    for side in [-1.0_f32, 1.0_f32] {
        let shell_mat = if side > 0.0 {
            &mats.shopper_pink
        } else {
            &mats.crystal_amethyst
        };
        add_part(
            &mut yoyo,
            &mesh_cache.sphere_16x8,
            shell_mat,
            Vector3::new(side * 0.056, 0.0, 0.0),
            Vector3::ZERO,
            Vector3::new(0.068, 0.245, 0.245),
            true,
        );
        add_part(
            &mut yoyo,
            &mesh_cache.torus_12x6,
            &mats.crystal_cyan,
            Vector3::new(side * 0.078, 0.0, 0.0),
            Vector3::new(0.0, 0.0, FRAC_PI_2),
            Vector3::new(0.225, 0.055, 0.225),
            false,
        );
        add_part(
            &mut yoyo,
            &mesh_cache.box_unit,
            &mats.hoard_glow,
            Vector3::new(side * 0.092, 0.0, 0.0),
            Vector3::ZERO,
            Vector3::new(0.012, 0.145, 0.032),
            false,
        );
    }
    root.add_child(&yoyo);
    (root, yoyo)
}

/// Build the chunky Swiss `AlpineCheeseWheel` returning `(root, cheese_wheel_pivot)`.
pub(super) fn build_alpine_cheese_wheel_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearAlpineCheeseWheel");

    // Rustic wooden alpine cheese-monger carry yoke gripping the wheel upright along `+Z`.
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.wood_plank,
        Vector3::new(0.0, -0.02, 0.12),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.048, 0.22, 0.048),
        true,
    );
    for side in [-0.115_f32, 0.115] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.wood_dark,
            Vector3::new(side, -0.01, 0.26),
            Vector3::ZERO,
            Vector3::new(0.024, 0.044, 0.22),
            false,
        );
    }
    // Animated rolling chunky golden Swiss cheese wheel studded with dark Swiss-cheese holes!
    let mut wheel = Node3D::new_alloc();
    wheel.set_name("AlpineCheeseWheelPivot");
    wheel.set_position(Vector3::new(0.0, 0.02, 0.36));
    add_part(
        &mut wheel,
        &mesh_cache.cyl_12,
        &mats.skate_yellow,
        Vector3::ZERO,
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(0.38, 0.185, 0.38),
        true,
    );
    // Slightly darker golden waxy alpine cheese rind rims around the outer wheel circumference.
    for side in [-0.088_f32, 0.088] {
        add_part(
            &mut wheel,
            &mesh_cache.torus_12x6,
            &mats.hay_gold,
            Vector3::new(side, 0.0, 0.0),
            Vector3::new(0.0, 0.0, FRAC_PI_2),
            Vector3::new(0.385, 0.068, 0.385),
            false,
        );
    }
    // 8 unmistakable recessed golden-orange Swiss-cheese hole dimples across both wheel faces!
    const HOLES: [(f32, f32, f32); 4] = [
        (0.072, 0.065, 0.068),
        (-0.082, 0.045, 0.056),
        (0.022, -0.088, 0.074),
        (-0.048, -0.052, 0.046),
    ];
    for side in [-1.0_f32, 1.0_f32] {
        for (hy, hz, size) in HOLES {
            add_part(
                &mut wheel,
                &mesh_cache.sphere_12x6,
                &mats.chicken_beak,
                Vector3::new(side * 0.092, hy, hz),
                Vector3::ZERO,
                Vector3::new(0.024, size, size),
                false,
            );
        }
    }
    root.add_child(&wheel);
    (root, wheel)
}

/// Build the spring-loaded `BoxingGloveTrap` returning `(root, boxing_spring_pivot)`.
pub(super) fn build_boxing_glove_trap_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearBoxingGloveTrap");

    // Compact red-and-gold ambush jack-box housing held in the paw.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.cup_red,
        Vector3::new(0.0, 0.0, 0.12),
        Vector3::ZERO,
        Vector3::new(0.145, 0.145, 0.145),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.gold,
        Vector3::new(0.0, 0.0, 0.195),
        Vector3::ZERO,
        Vector3::new(0.155, 0.155, 0.024),
        false,
    );
    // Animated telescoping silver zig-zag accordion spring tipped with a plump red boxing glove!
    let mut spring = Node3D::new_alloc();
    spring.set_name("BoxingGloveSpringPivot");
    spring.set_position(Vector3::new(0.0, 0.0, 0.20));
    // 4 crossed mirror-chrome accordion scissor-spring bars extending along `+Z`!
    for seg in 0..3 {
        let zc = 0.055 + (seg as f32) * 0.095;
        for tilt in [-0.62_f32, 0.62] {
            add_part(
                &mut spring,
                &mesh_cache.box_unit,
                &mats.mirror_chrome,
                Vector3::new(0.0, 0.0, zc),
                Vector3::new(0.0, tilt, 0.0),
                Vector3::new(0.125, 0.020, 0.018),
                false,
            );
        }
    }
    // Crisp white laced wrist cuff & oversized glossy bright-red padded leather boxing glove!
    add_part(
        &mut spring,
        &mesh_cache.cyl_12,
        &mats.porcelain_white,
        Vector3::new(0.0, 0.0, 0.345),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.135, 0.075, 0.135),
        true,
    );
    add_part(
        &mut spring,
        &mesh_cache.sphere_16x8,
        &mats.jetpack_red,
        Vector3::new(0.0, 0.010, 0.485),
        Vector3::ZERO,
        Vector3::new(0.225, 0.215, 0.255),
        true,
    );
    // Iconic tucked boxing-glove thumb lobe on the inner side!
    add_part(
        &mut spring,
        &mesh_cache.sphere_12x6,
        &mats.cup_red,
        Vector3::new(0.110, -0.028, 0.455),
        Vector3::ZERO,
        Vector3::new(0.088, 0.095, 0.125),
        true,
    );
    root.add_child(&spring);
    (root, spring)
}

/// Build the sleek ivory `MaestroBaton` returning `(root, baton_tip_pivot)`.
pub(super) fn build_maestro_baton_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearMaestroBaton");

    // Tapered sculpted cork pear-shaped maestro grip & gleaming gold collar ferrule!
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.wood_plank,
        Vector3::new(0.0, 0.0, 0.10),
        Vector3::ZERO,
        Vector3::new(0.068, 0.068, 0.145),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.gold,
        Vector3::new(0.0, 0.0, 0.172),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.064, 0.036, 0.064),
        false,
    );
    // Sleek pure-white ivory conducting baton shaft pointing forward-upward along `+Z`!
    add_part(
        &mut root,
        &mesh_cache.cone_10,
        &mats.porcelain_white,
        Vector3::new(0.0, 0.055, 0.455),
        Vector3::new(FRAC_PI_2 - 0.18, 0.0, 0.0),
        Vector3::new(0.032, 0.58, 0.032),
        true,
    );
    // Animated sparkling symphony conductor glow-tip & orbiting treble halo!
    let mut tip = Node3D::new_alloc();
    tip.set_name("MaestroBatonTipPivot");
    tip.set_position(Vector3::new(0.0, 0.108, 0.742));
    add_part(
        &mut tip,
        &mesh_cache.sphere_12x6,
        &mats.hoard_glow,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::splat(0.072),
        false,
    );
    add_part(
        &mut tip,
        &mesh_cache.torus_12x6,
        &mats.crystal_cyan,
        Vector3::ZERO,
        Vector3::new(0.45, 0.0, 0.35),
        Vector3::new(0.145, 0.048, 0.145),
        false,
    );
    add_part(
        &mut tip,
        &mesh_cache.sphere_12x6,
        &mats.lamp_glow,
        Vector3::new(0.072, 0.025, 0.0),
        Vector3::ZERO,
        Vector3::splat(0.030),
        false,
    );
    root.add_child(&tip);
    (root, tip)
}

/// Build the dual-antenna RC `PartyDroneRemote` returning `(root, drone_beacon_pivot)`.
pub(super) fn build_party_drone_remote_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearPartyDroneRemote");

    // Chunky dual-stick RC transmitter box held comfortably level in front of the paw!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.0, 0.24),
        Vector3::new(0.32, 0.0, 0.0),
        Vector3::new(0.24, 0.072, 0.18),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.trampoline_blue,
        Vector3::new(0.0, 0.034, 0.248),
        Vector3::new(0.32, 0.0, 0.0),
        Vector3::new(0.21, 0.014, 0.145),
        false,
    );
    // Glowing cyan center telemetry screen + twin red & yellow RC thumb joysticks!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.crystal_cyan,
        Vector3::new(0.0, 0.046, 0.258),
        Vector3::new(0.32, 0.0, 0.0),
        Vector3::new(0.072, 0.012, 0.056),
        false,
    );
    for (sx, stick_mat) in [(-0.072_f32, &mats.cup_red), (0.072, &mats.skate_yellow)] {
        add_part(
            &mut root,
            &mesh_cache.cyl_8,
            &mats.collar_silver,
            Vector3::new(sx, 0.068, 0.242),
            Vector3::new(0.32, 0.0, 0.0),
            Vector3::new(0.016, 0.056, 0.016),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            stick_mat,
            Vector3::new(sx, 0.096, 0.252),
            Vector3::ZERO,
            Vector3::splat(0.036),
            false,
        );
    }
    // Dual tall splayed chrome RC antennas jutting cleanly out of the front edge!
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.cyl_8,
            &mats.mirror_chrome,
            Vector3::new(side * 0.088, 0.125, 0.345),
            Vector3::new(0.22, 0.0, -side * 0.24),
            Vector3::new(0.018, 0.24, 0.018),
            false,
        );
    }
    // Animated pulsing & spinning rainbow party strobe beacon between the twin antennas!
    let mut beacon = Node3D::new_alloc();
    beacon.set_name("PartyDroneBeaconPivot");
    beacon.set_position(Vector3::new(0.0, 0.115, 0.340));
    add_part(
        &mut beacon,
        &mesh_cache.sphere_12x6,
        &mats.shopper_pink,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::splat(0.082),
        false,
    );
    for i in 0..4 {
        let ang = (i as f32 / 4.0) * TAU;
        let gem_mat = match i {
            0 => &mats.crystal_cyan,
            1 => &mats.hoard_glow,
            2 => &mats.crystal_amethyst,
            _ => &mats.lamp_glow,
        };
        add_part(
            &mut beacon,
            &mesh_cache.box_unit,
            gem_mat,
            Vector3::new(ang.sin() * 0.044, 0.0, ang.cos() * 0.044),
            Vector3::new(0.0, ang, 0.0),
            Vector3::new(0.028, 0.028, 0.020),
            false,
        );
    }
    root.add_child(&beacon);
    (root, beacon)
}

/// Build the vivid magenta `CartoonPaintRoller` returning `(root, paint_roller_pivot)`.
pub(super) fn build_cartoon_paint_roller_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearCartoonPaintRoller");

    // Bright safety-yellow ergonomic plastic paint-roller grip + chrome bent wire frame!
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.hard_hat_yellow,
        Vector3::new(0.0, 0.0, 0.12),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.068, 0.22, 0.068),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.mirror_chrome,
        Vector3::new(0.0, 0.0, 0.31),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.022, 0.20, 0.022),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.mirror_chrome,
        Vector3::new(-0.088, 0.0, 0.41),
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(0.022, 0.19, 0.022),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.mirror_chrome,
        Vector3::new(-0.175, 0.0, 0.475),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.022, 0.15, 0.022),
        false,
    );
    // Animated spinning plush roller drum dripping with vivid glowing neon-magenta bounce paint!
    let mut roller = Node3D::new_alloc();
    roller.set_name("CartoonPaintRollerPivot");
    roller.set_position(Vector3::new(0.0, 0.0, 0.545));
    add_part(
        &mut roller,
        &mesh_cache.cyl_12,
        &mats.shopper_pink,
        Vector3::ZERO,
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(0.155, 0.34, 0.155),
        true,
    );
    add_part(
        &mut roller,
        &mesh_cache.torus_12x6,
        &mats.crystal_amethyst,
        Vector3::new(-0.085, 0.0, 0.0),
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(0.165, 0.068, 0.165),
        false,
    );
    add_part(
        &mut roller,
        &mesh_cache.torus_12x6,
        &mats.crystal_amethyst,
        Vector3::new(0.085, 0.0, 0.0),
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(0.165, 0.068, 0.165),
        false,
    );
    // Glossy dripping neon-magenta bounce-paint beads clinging to the roller nap!
    for (dx, ang) in [(-0.10_f32, 0.4_f32), (0.0, 2.3), (0.11, 4.4)] {
        add_part(
            &mut roller,
            &mesh_cache.sphere_12x6,
            &mats.shopper_pink,
            Vector3::new(dx, ang.sin() * 0.082, ang.cos() * 0.082),
            Vector3::ZERO,
            Vector3::splat(0.048),
            false,
        );
    }
    root.add_child(&roller);
    (root, roller)
}

/// Build the oversized wooden `TitanSlingshot` returning `(root, slingshot_pouch_pivot)`.
pub(super) fn build_titan_slingshot_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearTitanSlingshot");

    // Chunky hand-carved wooden Y-fork slingshot held upright-forward!
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.wood_log,
        Vector3::new(0.0, -0.02, 0.24),
        Vector3::new(0.12, 0.0, 0.0),
        Vector3::new(0.072, 0.26, 0.072),
        true,
    );
    // Leather handle grip wrapping.
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.wood_dark,
        Vector3::new(0.0, -0.06, 0.23),
        Vector3::new(0.12, 0.0, 0.0),
        Vector3::new(0.080, 0.12, 0.080),
        false,
    );
    // Oversized left & right wooden Y-fork arms fanning upward!
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.cyl_12,
            &mats.wood_plank,
            Vector3::new(side * 0.095, 0.20, 0.27),
            Vector3::new(0.12, 0.0, -side * 0.44),
            Vector3::new(0.058, 0.28, 0.058),
            true,
        );
        // Red rubber anchor tie-wrap at each Y-fork horn tip!
        add_part(
            &mut root,
            &mesh_cache.torus_12x6,
            &mats.cup_red,
            Vector3::new(side * 0.155, 0.315, 0.29),
            Vector3::ZERO,
            Vector3::new(0.076, 0.048, 0.076),
            false,
        );
    }
    // Animated pulling bright-red elastic bands + dark leather launch pouch loaded with ammo!
    let mut pouch = Node3D::new_alloc();
    pouch.set_name("TitanSlingshotPouchPivot");
    pouch.set_position(Vector3::new(0.0, 0.315, 0.29));
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut pouch,
            &mesh_cache.box_unit,
            &mats.cup_red,
            Vector3::new(side * 0.082, 0.0, -0.095),
            Vector3::new(0.0, side * 0.64, 0.0),
            Vector3::new(0.024, 0.032, 0.24),
            false,
        );
    }
    add_part(
        &mut pouch,
        &mesh_cache.box_unit,
        &mats.wood_dark,
        Vector3::new(0.0, 0.0, -0.195),
        Vector3::ZERO,
        Vector3::new(0.095, 0.078, 0.036),
        true,
    );
    add_part(
        &mut pouch,
        &mesh_cache.sphere_12x6,
        &mats.gold,
        Vector3::new(0.0, 0.0, -0.160),
        Vector3::ZERO,
        Vector3::splat(0.074),
        false,
    );
    root.add_child(&pouch);
    (root, pouch)
}

/// Build the crystal-glass `ChaosSnowglobe` returning `(root, snowglobe_swirl_pivot)`.
pub(super) fn build_chaos_snowglobe_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearChaosSnowglobe");

    // Turned dark mahogany souvenir pedestal + gleaming golden island plaque!
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.wood_dark,
        Vector3::new(0.0, -0.045, 0.28),
        Vector3::ZERO,
        Vector3::new(0.24, 0.115, 0.24),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.gold,
        Vector3::new(0.0, 0.012, 0.28),
        Vector3::ZERO,
        Vector3::new(0.23, 0.055, 0.23),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.gold,
        Vector3::new(0.0, -0.045, 0.402),
        Vector3::ZERO,
        Vector3::new(0.115, 0.042, 0.014),
        false,
    );
    // Snowy miniature island terrain mound + charming frosted green pine tree inside!
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.porcelain_white,
        Vector3::new(0.0, 0.038, 0.28),
        Vector3::ZERO,
        Vector3::new(0.22, 0.075, 0.22),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.trunk_brown,
        Vector3::new(0.0, 0.088, 0.28),
        Vector3::ZERO,
        Vector3::new(0.028, 0.056, 0.028),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.cone_10,
        &mats.foliage_pine,
        Vector3::new(0.0, 0.145, 0.28),
        Vector3::ZERO,
        Vector3::new(0.125, 0.115, 0.125),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.cone_10,
        &mats.foliage_pine,
        Vector3::new(0.0, 0.205, 0.28),
        Vector3::ZERO,
        Vector3::new(0.090, 0.095, 0.090),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.cone_10,
        &mats.porcelain_white,
        Vector3::new(0.0, 0.242, 0.28),
        Vector3::ZERO,
        Vector3::new(0.052, 0.042, 0.052),
        false,
    );
    // Animated swirling glittering snowstorm crystal flurry inside the dome!
    let mut swirl = Node3D::new_alloc();
    swirl.set_name("SnowglobeSwirlPivot");
    swirl.set_position(Vector3::new(0.0, 0.155, 0.28));
    for i in 0..6 {
        let ang = (i as f32 / 6.0) * TAU;
        let fy = ((i as f32) - 2.5) * 0.032;
        let r = 0.095 - fy.abs() * 0.35;
        let flake_mat = if i % 2 == 0 {
            &mats.lamp_glow
        } else {
            &mats.crystal_cyan
        };
        add_part(
            &mut swirl,
            &mesh_cache.sphere_12x6,
            flake_mat,
            Vector3::new(ang.sin() * r, fy, ang.cos() * r),
            Vector3::ZERO,
            Vector3::splat(0.024),
            false,
        );
    }
    root.add_child(&swirl);
    // Crystal-clear translucent snowglobe glass sphere enveloping the snowy miniature pine!
    add_part(
        &mut root,
        &mesh_cache.sphere_16x8,
        &mats.glass_dome,
        Vector3::new(0.0, 0.155, 0.28),
        Vector3::ZERO,
        Vector3::splat(0.325),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.lamp_glow,
        Vector3::new(0.088, 0.232, 0.365),
        Vector3::ZERO,
        Vector3::splat(0.032),
        false,
    );
    (root, swirl)
}
