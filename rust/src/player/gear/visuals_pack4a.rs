//! Low-poly 3D wearable attachment builders for Pack 4A wearables (indices `100..125`:
//! 10 Head + 10 Face + first 5 Back wearables) (GDExtension bridge).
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
// Head Slot Builders (10 — indices 100..110) — attached to `rig.head_socket`
// ---------------------------------------------------------------------------

/// Build the glowing arcade `PinballBumperCrown` returning `(root, bumper_ring_pivot)`.
pub(super) fn build_pinball_bumper_crown_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearPinballBumperCrown");

    // Dark-steel base pedestal & gleaming chrome bumper skirt gripping the ferret's crown.
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.steel_dark,
        Vector3::new(0.0, 0.032, 0.0),
        Vector3::ZERO,
        Vector3::new(0.32, 0.064, 0.32),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.mirror_chrome,
        Vector3::new(0.0, 0.056, 0.0),
        Vector3::ZERO,
        Vector3::new(0.35, 0.14, 0.35),
        false,
    );
    // Flared neon-pink arcade mushroom pop-bumper cap + glowing golden bullseye dome!
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.shopper_pink,
        Vector3::new(0.0, 0.125, 0.0),
        Vector3::ZERO,
        Vector3::new(0.42, 0.088, 0.42),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_16x8,
        &mats.cup_red,
        Vector3::new(0.0, 0.175, 0.0),
        Vector3::ZERO,
        Vector3::new(0.38, 0.145, 0.38),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.hoard_glow,
        Vector3::new(0.0, 0.242, 0.0),
        Vector3::ZERO,
        Vector3::new(0.18, 0.065, 0.18),
        false,
    );
    // Glowing golden arcade star bars atop the pop-bumper cap.
    for rot_y in [0.0_f32, FRAC_PI_2] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.lamp_glow,
            Vector3::new(0.0, 0.268, 0.0),
            Vector3::new(0.0, rot_y, 0.0),
            Vector3::new(0.14, 0.018, 0.038),
            false,
        );
    }
    // Animated spinning neon-cyan bumper ring studded with 6 gleaming silver arcade posts!
    let mut ring = Node3D::new_alloc();
    ring.set_name("PinballBumperRingPivot");
    ring.set_position(Vector3::new(0.0, 0.125, 0.0));
    add_part(
        &mut ring,
        &mesh_cache.torus_12x6,
        &mats.crystal_cyan,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(0.48, 0.16, 0.48),
        false,
    );
    for i in 0..6 {
        let ang = (i as f32 / 6.0) * TAU;
        let sx = ang.sin() * 0.235;
        let sz = ang.cos() * 0.235;
        add_part(
            &mut ring,
            &mesh_cache.sphere_12x6,
            &mats.mirror_chrome,
            Vector3::new(sx, 0.008, sz),
            Vector3::ZERO,
            Vector3::splat(0.052),
            false,
        );
        let bulb_mat = if i % 2 == 0 {
            &mats.hoard_glow
        } else {
            &mats.crystal_amethyst
        };
        add_part(
            &mut ring,
            &mesh_cache.sphere_12x6,
            bulb_mat,
            Vector3::new(sx * 0.88, 0.064, sz * 0.88),
            Vector3::ZERO,
            Vector3::splat(0.036),
            false,
        );
    }
    root.add_child(&ring);
    (root, ring)
}

/// Build the puffy thunderhead `StormcloudBeanie` returning `(root, lightning_bolt_pivot)`.
pub(super) fn build_stormcloud_beanie_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearStormcloudBeanie");

    // Navy rain-hat headband & chrome umbrella center mast supporting the stormcloud canopy!
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.captain_navy,
        Vector3::new(0.0, 0.025, 0.0),
        Vector3::ZERO,
        Vector3::new(0.35, 0.16, 0.35),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.collar_silver,
        Vector3::new(0.0, 0.145, 0.0),
        Vector3::ZERO,
        Vector3::new(0.028, 0.24, 0.028),
        false,
    );
    // Multi-lobed puffy dark-slate stormcloud umbrella canopy hovering cleanly above the head.
    const PUFFS: [([f32; 3], [f32; 3], usize); 7] = [
        ([0.0, 0.275, 0.0], [0.38, 0.22, 0.34], 0),
        ([-0.175, 0.235, 0.035], [0.26, 0.18, 0.24], 1),
        ([0.175, 0.235, 0.035], [0.26, 0.18, 0.24], 1),
        ([-0.115, 0.240, -0.145], [0.25, 0.17, 0.24], 2),
        ([0.115, 0.240, -0.145], [0.25, 0.17, 0.24], 0),
        ([0.0, 0.245, 0.155], [0.26, 0.17, 0.23], 1),
        ([0.0, 0.345, -0.020], [0.24, 0.16, 0.22], 2),
    ];
    for (pos, scale, m_idx) in PUFFS {
        let mat = match m_idx {
            0 => &mats.roof_slate,
            1 => &mats.cave_rock_dark,
            _ => &mats.stone_dark,
        };
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            mat,
            Vector3::new(pos[0], pos[1], pos[2]),
            Vector3::ZERO,
            Vector3::new(scale[0], scale[1], scale[2]),
            true,
        );
    }
    // Dangling translucent cyan raindrops ringing the underside of the cloud.
    for i in 0..4 {
        let ang = (i as f32 / 4.0) * TAU + FRAC_PI_4;
        add_part(
            &mut root,
            &mesh_cache.cone_10,
            &mats.glass_cyan,
            Vector3::new(ang.sin() * 0.20, 0.145, ang.cos() * 0.19),
            Vector3::ZERO,
            Vector3::new(0.032, 0.068, 0.032),
            false,
        );
    }
    // Animated dangling jagged glowing yellow lightning bolt beneath the front-right brow!
    let mut bolt = Node3D::new_alloc();
    bolt.set_name("StormcloudLightningPivot");
    bolt.set_position(Vector3::new(0.11, 0.20, 0.13));
    add_part(
        &mut bolt,
        &mesh_cache.box_unit,
        &mats.hoard_glow,
        Vector3::new(0.0, -0.032, 0.0),
        Vector3::new(0.0, 0.0, -0.34),
        Vector3::new(0.032, 0.088, 0.024),
        false,
    );
    add_part(
        &mut bolt,
        &mesh_cache.box_unit,
        &mats.ancient_relic_gold,
        Vector3::new(0.020, -0.082, 0.0),
        Vector3::new(0.0, 0.0, 0.42),
        Vector3::new(0.028, 0.078, 0.022),
        false,
    );
    add_part(
        &mut bolt,
        &mesh_cache.cone_10,
        &mats.lamp_glow,
        Vector3::new(0.004, -0.132, 0.0),
        Vector3::new(PI, 0.0, -0.22),
        Vector3::new(0.034, 0.072, 0.026),
        false,
    );
    root.add_child(&bolt);
    (root, bolt)
}

/// Build the tall dapper black-and-white spotted `DominoTopHat` with front domino plaque.
pub(super) fn build_domino_top_hat_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearDominoTopHat");

    // Wide glossy jet-black stovepipe brim & crisp ivory satin ribbon band.
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.eye_black,
        Vector3::new(0.0, 0.022, 0.0),
        Vector3::ZERO,
        Vector3::new(0.54, 0.032, 0.54),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.porcelain_white,
        Vector3::new(0.0, 0.068, 0.0),
        Vector3::ZERO,
        Vector3::new(0.355, 0.064, 0.355),
        false,
    );
    // Tall glossy black top-hat cylinder & gleaming white crown rim.
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.eye_black,
        Vector3::new(0.0, 0.255, 0.0),
        Vector3::ZERO,
        Vector3::new(0.34, 0.36, 0.34),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.porcelain_white,
        Vector3::new(0.0, 0.430, 0.0),
        Vector3::ZERO,
        Vector3::new(0.35, 0.09, 0.35),
        false,
    );
    // Iconic ivory domino tile plaque on the front (+Z) with golden divider bar & 6 black pips!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.porcelain_white,
        Vector3::new(0.0, 0.255, 0.165),
        Vector3::ZERO,
        Vector3::new(0.145, 0.255, 0.032),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.gold,
        Vector3::new(0.0, 0.255, 0.182),
        Vector3::ZERO,
        Vector3::new(0.125, 0.014, 0.012),
        false,
    );
    const FRONT_PIPS: [(f32, f32); 6] = [
        (-0.032, 0.330),
        (0.032, 0.292),
        (-0.034, 0.215),
        (0.034, 0.215),
        (-0.034, 0.165),
        (0.034, 0.165),
    ];
    for (px, py) in FRONT_PIPS {
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.eye_black,
            Vector3::new(px, py, 0.182),
            Vector3::ZERO,
            Vector3::new(0.026, 0.026, 0.016),
            false,
        );
    }
    // Crisp white domino pips spotted around the glossy black sides & back!
    for i in 1..6 {
        let ang = (i as f32 / 6.0) * TAU;
        let sx = ang.sin() * 0.170;
        let sz = ang.cos() * 0.170;
        for dy in [0.195_f32, 0.315] {
            add_part(
                &mut root,
                &mesh_cache.sphere_12x6,
                &mats.porcelain_white,
                Vector3::new(sx, dy, sz),
                Vector3::ZERO,
                Vector3::splat(0.032),
                false,
            );
        }
    }
    root
}

/// Build the 3-prong colorful `JugglerJesterCap` returning `(root, juggled_orbs_pivot)`.
pub(super) fn build_juggler_jester_cap_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearJugglerJesterCap");

    // Royal gold scalloped jester collar & snug velvet skullcap.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.gold,
        Vector3::new(0.0, 0.028, 0.0),
        Vector3::ZERO,
        Vector3::new(0.36, 0.20, 0.36),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.musician_purple,
        Vector3::new(0.0, 0.088, 0.0),
        Vector3::ZERO,
        Vector3::new(0.32, 0.19, 0.32),
        true,
    );
    // 3 iconic floppy colorful jester prongs sweeping outward with gleaming golden jingle bells!
    const PRONGS: [([f32; 3], [f32; 3], [f32; 3], usize); 3] = [
        (
            [-0.15, 0.21, 0.05],
            [0.22, 0.0, 0.78],
            [-0.26, 0.26, 0.09],
            0,
        ),
        (
            [0.15, 0.21, 0.05],
            [0.22, 0.0, -0.78],
            [0.26, 0.26, 0.09],
            1,
        ),
        ([0.0, 0.22, -0.15], [-0.82, 0.0, 0.0], [0.0, 0.27, -0.27], 2),
    ];
    for (pos, rot, bell_pos, m_idx) in PRONGS {
        let prong_mat = match m_idx {
            0 => &mats.cup_red,
            1 => &mats.trampoline_blue,
            _ => &mats.skate_yellow,
        };
        add_part(
            &mut root,
            &mesh_cache.cone_10,
            prong_mat,
            Vector3::new(pos[0], pos[1], pos[2]),
            Vector3::new(rot[0], rot[1], rot[2]),
            Vector3::new(0.135, 0.30, 0.135),
            true,
        );
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.gold,
            Vector3::new(bell_pos[0], bell_pos[1], bell_pos[2]),
            Vector3::ZERO,
            Vector3::splat(0.072),
            false,
        );
    }
    // Animated orbiting trio of glowing juggled arcade orbs floating above the jester cap!
    let mut orbs = Node3D::new_alloc();
    orbs.set_name("JugglerOrbsPivot");
    orbs.set_position(Vector3::new(0.0, 0.39, 0.0));
    const ORB_SPECS: [([f32; 3], usize); 3] = [
        ([0.16, 0.04, 0.0], 0),
        ([-0.16, -0.02, 0.04], 1),
        ([0.0, 0.11, -0.09], 2),
    ];
    for (p, idx) in ORB_SPECS {
        let orb_mat = match idx {
            0 => &mats.crystal_cyan,
            1 => &mats.shopper_pink,
            _ => &mats.hoard_glow,
        };
        add_part(
            &mut orbs,
            &mesh_cache.sphere_12x6,
            orb_mat,
            Vector3::new(p[0], p[1], p[2]),
            Vector3::ZERO,
            Vector3::splat(0.076),
            false,
        );
    }
    root.add_child(&orbs);
    (root, orbs)
}

/// Build the alpine chalet `CuckooClockHelm` returning `(root, cuckoo_bird_pivot)`.
pub(super) fn build_cuckoo_clock_helm_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearCuckooClockHelm");

    // Wooden Bavarian chalet clock house seated snugly on the crown.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.wood_plank,
        Vector3::new(0.0, 0.165, 0.0),
        Vector3::ZERO,
        Vector3::new(0.28, 0.29, 0.24),
        true,
    );
    // Steep overhanging alpine pitched chalet roof panels & central ridge beam.
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.roof_red,
            Vector3::new(side * 0.115, 0.345, 0.0),
            Vector3::new(0.0, 0.0, -side * 0.72),
            Vector3::new(0.27, 0.036, 0.32),
            true,
        );
        // Hanging brass pine-cone clock weights on slender chains beside the ears!
        add_part(
            &mut root,
            &mesh_cache.cyl_8,
            &mats.brass_trim,
            Vector3::new(side * 0.165, 0.045, -0.02),
            Vector3::ZERO,
            Vector3::new(0.014, 0.14, 0.014),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.cone_10,
            &mats.gold,
            Vector3::new(side * 0.165, -0.045, -0.02),
            Vector3::new(PI, 0.0, 0.0),
            Vector3::new(0.056, 0.095, 0.056),
            false,
        );
    }
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.wood_dark,
        Vector3::new(0.0, 0.425, 0.0),
        Vector3::ZERO,
        Vector3::new(0.052, 0.048, 0.33),
        false,
    );
    // Gleaming golden clock dial with porcelain face and crisp dark clock hands on front (+Z).
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.gold,
        Vector3::new(0.0, 0.140, 0.125),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.165, 0.085, 0.165),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.porcelain_white,
        Vector3::new(0.0, 0.140, 0.124),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.140, 0.016, 0.140),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.eye_black,
        Vector3::new(0.0, 0.158, 0.136),
        Vector3::ZERO,
        Vector3::new(0.012, 0.052, 0.010),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.eye_black,
        Vector3::new(0.020, 0.140, 0.136),
        Vector3::ZERO,
        Vector3::new(0.044, 0.012, 0.010),
        false,
    );
    // Upper dark belfry arch window & wooden perch ledge.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.wood_dark,
        Vector3::new(0.0, 0.268, 0.124),
        Vector3::ZERO,
        Vector3::new(0.090, 0.090, 0.022),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.wood_plank,
        Vector3::new(0.0, 0.220, 0.155),
        Vector3::ZERO,
        Vector3::new(0.11, 0.018, 0.065),
        false,
    );
    // Animated popping & wagging golden mini cuckoo bird + swinging shutter door!
    let mut cuckoo = Node3D::new_alloc();
    cuckoo.set_name("CuckooBirdPivot");
    cuckoo.set_position(Vector3::new(0.0, 0.265, 0.148));
    add_part(
        &mut cuckoo,
        &mesh_cache.sphere_12x6,
        &mats.ancient_relic_gold,
        Vector3::new(0.0, 0.0, 0.024),
        Vector3::ZERO,
        Vector3::new(0.062, 0.058, 0.074),
        false,
    );
    add_part(
        &mut cuckoo,
        &mesh_cache.cone_10,
        &mats.chicken_beak,
        Vector3::new(0.0, 0.006, 0.072),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.028, 0.046, 0.024),
        false,
    );
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut cuckoo,
            &mesh_cache.box_unit,
            &mats.gold,
            Vector3::new(side * 0.046, 0.008, 0.016),
            Vector3::new(0.0, 0.0, -side * 0.35),
            Vector3::new(0.048, 0.014, 0.044),
            false,
        );
    }
    root.add_child(&cuckoo);
    (root, cuckoo)
}

/// Build the brass headlamp `MoleMinerHelmet` returning `(root, drill_tip_pivot)`.
pub(super) fn build_mole_miner_helmet_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearMoleMinerHelmet");

    // Ribbed antique-brass miner helmet dome & reinforced safety brim.
    add_part(
        &mut root,
        &mesh_cache.sphere_16x8,
        &mats.brass_trim,
        Vector3::new(0.0, 0.095, 0.0),
        Vector3::ZERO,
        Vector3::new(0.38, 0.25, 0.40),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.gold,
        Vector3::new(0.0, 0.022, 0.015),
        Vector3::ZERO,
        Vector3::new(0.45, 0.028, 0.46),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.hard_hat_yellow,
        Vector3::new(0.0, 0.195, -0.02),
        Vector3::ZERO,
        Vector3::new(0.068, 0.056, 0.30),
        false,
    );
    // Leather mining ear-guard flaps & battery pack clip on rear.
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.wood_dark,
            Vector3::new(side * 0.185, 0.002, -0.02),
            Vector3::new(0.0, 0.0, side * 0.14),
            Vector3::new(0.028, 0.095, 0.11),
            false,
        );
    }
    // Chunky gleaming chrome headlamp housing + blazing warm visor lamp bulb!
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.steel_dark,
        Vector3::new(0.0, 0.115, 0.195),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.115, 0.095, 0.115),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.mirror_chrome,
        Vector3::new(0.0, 0.115, 0.238),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.122, 0.065, 0.122),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.lamp_glow,
        Vector3::new(0.0, 0.115, 0.236),
        Vector3::ZERO,
        Vector3::new(0.092, 0.092, 0.044),
        false,
    );
    // Animated spinning miniature steel burrowing auger drill tip perched above the headlamp!
    let mut drill_mount = Node3D::new_alloc();
    drill_mount.set_name("MoleDrillMount");
    drill_mount.set_position(Vector3::new(0.0, 0.245, 0.065));
    drill_mount.set_rotation(Vector3::new(0.45, 0.0, 0.0));
    let mut drill = Node3D::new_alloc();
    drill.set_name("MoleDrillTipPivot");
    add_part(
        &mut drill,
        &mesh_cache.cone_10,
        &mats.mirror_chrome,
        Vector3::new(0.0, 0.075, 0.0),
        Vector3::ZERO,
        Vector3::new(0.11, 0.18, 0.11),
        true,
    );
    for (ry, r) in [(0.028_f32, 0.115_f32), (0.074, 0.085), (0.118, 0.056)] {
        add_part(
            &mut drill,
            &mesh_cache.torus_12x6,
            &mats.steel_dark,
            Vector3::new(0.0, ry, 0.0),
            Vector3::new(0.20, 0.0, 0.0),
            Vector3::new(r, 0.06, r),
            false,
        );
    }
    drill_mount.add_child(&drill);
    root.add_child(&drill_mount);
    (root, drill)
}

/// Build the satellite `OrbitalDishBeanie` returning `(root, dish_emitter_pivot)`.
pub(super) fn build_orbital_dish_beanie_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearOrbitalDishBeanie");

    // Snug navy tech beanie cap & ribbed blue cuff.
    add_part(
        &mut root,
        &mesh_cache.sphere_16x8,
        &mats.captain_navy,
        Vector3::new(0.0, 0.075, 0.0),
        Vector3::ZERO,
        Vector3::new(0.35, 0.21, 0.35),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.trampoline_blue,
        Vector3::new(0.0, 0.028, 0.0),
        Vector3::ZERO,
        Vector3::new(0.37, 0.18, 0.37),
        false,
    );
    // Articulated parabolic silver satellite dish assembly tilted skyward-forward.
    let mut dish = Node3D::new_alloc();
    dish.set_name("OrbitalDishEmitterPivot");
    dish.set_position(Vector3::new(0.0, 0.215, -0.01));
    dish.set_rotation(Vector3::new(0.42, 0.0, 0.0));
    add_part(
        &mut dish,
        &mesh_cache.cyl_8,
        &mats.steel_dark,
        Vector3::new(0.0, -0.035, 0.0),
        Vector3::ZERO,
        Vector3::new(0.056, 0.085, 0.056),
        false,
    );
    // Concave-looking parabolic dish saucer + gleaming mirror-chrome outer rim!
    add_part(
        &mut dish,
        &mesh_cache.sphere_16x8,
        &mats.collar_silver,
        Vector3::new(0.0, 0.035, 0.0),
        Vector3::ZERO,
        Vector3::new(0.44, 0.11, 0.44),
        true,
    );
    add_part(
        &mut dish,
        &mesh_cache.torus_12x6,
        &mats.mirror_chrome,
        Vector3::new(0.0, 0.075, 0.0),
        Vector3::ZERO,
        Vector3::new(0.45, 0.13, 0.45),
        false,
    );
    add_part(
        &mut dish,
        &mesh_cache.cyl_12,
        &mats.steel,
        Vector3::new(0.0, 0.068, 0.0),
        Vector3::ZERO,
        Vector3::new(0.28, 0.022, 0.28),
        false,
    );
    // 3 feed-horn tripod struts converging on a glowing blinking cyan orbital emitter tip!
    for i in 0..3 {
        let ang = (i as f32 / 3.0) * TAU;
        add_part(
            &mut dish,
            &mesh_cache.cyl_8,
            &mats.steel_dark,
            Vector3::new(ang.sin() * 0.082, 0.145, ang.cos() * 0.082),
            Vector3::new(-ang.cos() * 0.56, 0.0, ang.sin() * 0.56),
            Vector3::new(0.016, 0.185, 0.016),
            false,
        );
    }
    add_part(
        &mut dish,
        &mesh_cache.sphere_12x6,
        &mats.crystal_cyan,
        Vector3::new(0.0, 0.235, 0.0),
        Vector3::ZERO,
        Vector3::splat(0.082),
        false,
    );
    add_part(
        &mut dish,
        &mesh_cache.torus_12x6,
        &mats.glow_mushroom_cyan,
        Vector3::new(0.0, 0.235, 0.0),
        Vector3::ZERO,
        Vector3::new(0.135, 0.055, 0.135),
        false,
    );
    root.add_child(&dish);
    (root, dish)
}

/// Build the velvet marionette `PuppeteerBeret` returning `(root, cross_bar_pivot)`.
pub(super) fn build_puppeteer_beret_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearPuppeteerBeret");

    // Jaunty tilted crimson-velvet puppeteer beret & dark satin brim band.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.eye_black,
        Vector3::new(0.0, 0.025, 0.0),
        Vector3::ZERO,
        Vector3::new(0.35, 0.16, 0.35),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_16x8,
        &mats.velvet_red,
        Vector3::new(0.032, 0.098, -0.010),
        Vector3::new(-0.08, 0.0, -0.18),
        Vector3::new(0.45, 0.155, 0.44),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.velvet_red,
        Vector3::new(0.055, 0.175, -0.015),
        Vector3::new(0.0, 0.0, -0.22),
        Vector3::new(0.032, 0.055, 0.032),
        false,
    );
    // Slender vertical brass support rod holding the miniature wooden marionette cross-bar!
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.brass_trim,
        Vector3::new(0.0, 0.255, 0.0),
        Vector3::ZERO,
        Vector3::new(0.018, 0.18, 0.018),
        false,
    );
    // Animated rocking wooden marionette cross-bar + 4 dangling golden puppet strings!
    let mut crossbar = Node3D::new_alloc();
    crossbar.set_name("PuppeteerCrossbarPivot");
    crossbar.set_position(Vector3::new(0.0, 0.350, 0.0));
    add_part(
        &mut crossbar,
        &mesh_cache.box_unit,
        &mats.wood_plank,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(0.38, 0.028, 0.044),
        true,
    );
    add_part(
        &mut crossbar,
        &mesh_cache.box_unit,
        &mats.wood_plank,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(0.044, 0.028, 0.34),
        true,
    );
    add_part(
        &mut crossbar,
        &mesh_cache.sphere_12x6,
        &mats.gold,
        Vector3::new(0.0, 0.022, 0.0),
        Vector3::ZERO,
        Vector3::splat(0.048),
        false,
    );
    const STRING_TIPS: [(f32, f32); 4] = [(-0.17, 0.0), (0.17, 0.0), (0.0, 0.15), (0.0, -0.15)];
    for (sx, sz) in STRING_TIPS {
        add_part(
            &mut crossbar,
            &mesh_cache.cyl_8,
            &mats.hoard_glow,
            Vector3::new(sx, -0.095, sz),
            Vector3::ZERO,
            Vector3::new(0.010, 0.18, 0.010),
            false,
        );
        add_part(
            &mut crossbar,
            &mesh_cache.sphere_12x6,
            &mats.ancient_relic_gold,
            Vector3::new(sx, -0.185, sz),
            Vector3::ZERO,
            Vector3::splat(0.032),
            false,
        );
    }
    root.add_child(&crossbar);
    (root, crossbar)
}

/// Build the oversized propeller `ChopperBeanie` returning `(root, chopper_rotor_pivot)`.
pub(super) fn build_chopper_beanie_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearChopperBeanie");

    // Cheerful colorful 4-panel propeller beanie cap & yellow brim cuff!
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.skate_yellow,
        Vector3::new(0.0, 0.025, 0.0),
        Vector3::ZERO,
        Vector3::new(0.36, 0.16, 0.36),
        true,
    );
    const PANELS: [([f32; 3], usize); 4] = [
        ([0.055, 0.088, 0.055], 0),
        ([-0.055, 0.088, 0.055], 1),
        ([0.055, 0.088, -0.055], 2),
        ([-0.055, 0.088, -0.055], 3),
    ];
    for (p, idx) in PANELS {
        let p_mat = match idx {
            0 => &mats.cup_red,
            1 => &mats.trampoline_blue,
            2 => &mats.foliage_meadow,
            _ => &mats.skate_yellow,
        };
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            p_mat,
            Vector3::new(p[0], p[1], p[2]),
            Vector3::ZERO,
            Vector3::new(0.24, 0.18, 0.24),
            true,
        );
    }
    // Tall chrome VTOL rotor mast & gleaming brass collar.
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.mirror_chrome,
        Vector3::new(0.0, 0.215, 0.0),
        Vector3::ZERO,
        Vector3::new(0.044, 0.15, 0.044),
        true,
    );
    // Animated oversized twin-blade helicopter rotor assembly!
    let mut rotor = Node3D::new_alloc();
    rotor.set_name("ChopperRotorPivot");
    rotor.set_position(Vector3::new(0.0, 0.295, 0.0));
    add_part(
        &mut rotor,
        &mesh_cache.sphere_12x6,
        &mats.gold,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(0.095, 0.072, 0.095),
        false,
    );
    // Oversized twin counter-balanced rotor blades with high-vis yellow safety tips!
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut rotor,
            &mesh_cache.box_unit,
            &mats.steel_dark,
            Vector3::new(side * 0.23, 0.0, 0.0),
            Vector3::new(0.14 * side, 0.0, 0.0),
            Vector3::new(0.42, 0.016, 0.076),
            true,
        );
        add_part(
            &mut rotor,
            &mesh_cache.box_unit,
            &mats.hard_hat_yellow,
            Vector3::new(side * 0.42, 0.0, 0.0),
            Vector3::new(0.14 * side, 0.0, 0.0),
            Vector3::new(0.088, 0.018, 0.078),
            false,
        );
    }
    // Secondary cross-stabilizer mini blades & subtle glowing cyan hover-disc halo!
    add_part(
        &mut rotor,
        &mesh_cache.box_unit,
        &mats.collar_silver,
        Vector3::new(0.0, 0.020, 0.0),
        Vector3::ZERO,
        Vector3::new(0.040, 0.012, 0.30),
        false,
    );
    add_part(
        &mut rotor,
        &mesh_cache.torus_12x6,
        &mats.crystal_cyan,
        Vector3::new(0.0, 0.004, 0.0),
        Vector3::ZERO,
        Vector3::new(0.76, 0.032, 0.76),
        false,
    );
    root.add_child(&rotor);
    (root, rotor)
}

/// Build the rocky glowing `VolcanoTikiCrown` returning `(root, magma_crater_pivot)`.
pub(super) fn build_volcano_tiki_crown_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearVolcanoTikiCrown");

    // Carved volcanic basalt cone skirt & jagged obsidian crown peaks.
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.cave_rock_dark,
        Vector3::new(0.0, 0.135, 0.0),
        Vector3::ZERO,
        Vector3::new(0.38, 0.25, 0.38),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.cliff_rock,
        Vector3::new(0.0, 0.032, 0.0),
        Vector3::ZERO,
        Vector3::new(0.41, 0.18, 0.41),
        true,
    );
    for i in 0..6 {
        let ang = (i as f32 / 6.0) * TAU;
        add_part(
            &mut root,
            &mesh_cache.cone_10,
            &mats.cave_rock_dark,
            Vector3::new(ang.sin() * 0.155, 0.275, ang.cos() * 0.155),
            Vector3::new(ang.cos() * 0.12, 0.0, -ang.sin() * 0.12),
            Vector3::new(0.115, 0.145, 0.115),
            true,
        );
    }
    // Carved wooden tiki mask face on the front (+Z) with glowing magma eyes & grin!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.wood_plank,
        Vector3::new(0.0, 0.125, 0.180),
        Vector3::ZERO,
        Vector3::new(0.175, 0.185, 0.044),
        true,
    );
    for side in [-0.045_f32, 0.045] {
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.glow_mushroom_amber,
            Vector3::new(side, 0.155, 0.204),
            Vector3::ZERO,
            Vector3::new(0.044, 0.032, 0.022),
            false,
        );
    }
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.porcelain_white,
        Vector3::new(0.0, 0.080, 0.202),
        Vector3::ZERO,
        Vector3::new(0.105, 0.032, 0.018),
        false,
    );
    // Glowing molten crater rim ring + animated bubbling magma pool & ember chunks!
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.glow_mushroom_amber,
        Vector3::new(0.0, 0.268, 0.0),
        Vector3::ZERO,
        Vector3::new(0.32, 0.14, 0.32),
        false,
    );
    let mut magma = Node3D::new_alloc();
    magma.set_name("VolcanoMagmaCraterPivot");
    magma.set_position(Vector3::new(0.0, 0.285, 0.0));
    add_part(
        &mut magma,
        &mesh_cache.sphere_12x6,
        &mats.glow_mushroom_amber,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(0.24, 0.11, 0.24),
        false,
    );
    for (ex, ey, ez, s, is_hot) in [
        (-0.055_f32, 0.075_f32, 0.035_f32, 0.058_f32, true),
        (0.062, 0.095, -0.025, 0.052, false),
        (0.0, 0.135, 0.012, 0.064, true),
    ] {
        let ember_mat = if is_hot {
            &mats.hoard_glow
        } else {
            &mats.cup_red
        };
        add_part(
            &mut magma,
            &mesh_cache.sphere_12x6,
            ember_mat,
            Vector3::new(ex, ey, ez),
            Vector3::ZERO,
            Vector3::splat(s),
            false,
        );
    }
    root.add_child(&magma);
    (root, magma)
}

// ---------------------------------------------------------------------------
// Face Slot Builders (10 — indices 110..120) — attached to `rig.face_socket`
// ---------------------------------------------------------------------------

/// Build the faceted prism `KaleidoscopeGoggles` returning `(root, saturn_ring_pivot)`.
pub(super) fn build_kaleidoscope_goggles_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearKaleidoscopeGoggles");

    // Ornate brushed-brass bridge & side straps.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.brass_trim,
        Vector3::new(0.0, 0.008, 0.020),
        Vector3::ZERO,
        Vector3::new(0.052, 0.020, 0.024),
        false,
    );
    for side in [-1.0_f32, 1.0_f32] {
        let ex = side * 0.060;
        add_part(
            &mut root,
            &mesh_cache.cyl_12,
            &mats.brass_trim,
            Vector3::new(ex, 0.008, 0.022),
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::new(0.112, 0.054, 0.112),
            true,
        );
        // Multicolor faceted kaleidoscope prism segments nested inside each goggle barrel!
        for k in 0..4 {
            let ang = (k as f32 / 4.0) * TAU + FRAC_PI_4;
            let facet_mat = match k {
                0 => &mats.crystal_amethyst,
                1 => &mats.crystal_cyan,
                2 => &mats.shopper_pink,
                _ => &mats.hoard_glow,
            };
            add_part(
                &mut root,
                &mesh_cache.sphere_12x6,
                facet_mat,
                Vector3::new(ex + ang.cos() * 0.022, 0.008 + ang.sin() * 0.022, 0.048),
                Vector3::ZERO,
                Vector3::new(0.042, 0.042, 0.020),
                false,
            );
        }
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.musician_purple,
            Vector3::new(side * 0.110, 0.008, -0.052),
            Vector3::ZERO,
            Vector3::new(0.016, 0.026, 0.138),
            false,
        );
    }
    // Animated tilted miniature planetary Saturn ring orbiting around the kaleidoscope goggles!
    let mut ring = Node3D::new_alloc();
    ring.set_name("KaleidoscopeSaturnRingPivot");
    ring.set_position(Vector3::new(0.0, 0.012, 0.045));
    add_part(
        &mut ring,
        &mesh_cache.torus_12x6,
        &mats.crystal_amethyst,
        Vector3::ZERO,
        Vector3::new(0.32, 0.0, 0.28),
        Vector3::new(0.285, 0.068, 0.285),
        false,
    );
    add_part(
        &mut ring,
        &mesh_cache.torus_12x6,
        &mats.crystal_cyan,
        Vector3::ZERO,
        Vector3::new(-0.28, 0.0, -0.24),
        Vector3::new(0.245, 0.058, 0.245),
        false,
    );
    add_part(
        &mut ring,
        &mesh_cache.sphere_12x6,
        &mats.hoard_glow,
        Vector3::new(0.145, 0.040, 0.0),
        Vector3::ZERO,
        Vector3::splat(0.032),
        false,
    );
    root.add_child(&ring);
    (root, ring)
}

/// Build the chunky retro comic-book `XRayBlueprintSpecs` with red-black frames & cyan X-ray bullseyes.
pub(super) fn build_xray_blueprint_specs_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearXRayBlueprintSpecs");

    // Chunky retro comic-book red brow bar & glossy black nose bridge!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.cup_red,
        Vector3::new(0.0, 0.044, 0.022),
        Vector3::ZERO,
        Vector3::new(0.232, 0.024, 0.026),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.eye_black,
        Vector3::new(0.0, 0.008, 0.020),
        Vector3::ZERO,
        Vector3::new(0.048, 0.020, 0.022),
        false,
    );
    for side in [-1.0_f32, 1.0_f32] {
        let ex = side * 0.060;
        // Chunky black outer novelty ring + concentric red/white/glowing cyan X-ray spiral lenses!
        add_part(
            &mut root,
            &mesh_cache.torus_12x6,
            &mats.eye_black,
            Vector3::new(ex, 0.008, 0.022),
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::new(0.122, 0.088, 0.122),
            true,
        );
        add_part(
            &mut root,
            &mesh_cache.cyl_12,
            &mats.porcelain_white,
            Vector3::new(ex, 0.008, 0.026),
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::new(0.096, 0.014, 0.096),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.torus_12x6,
            &mats.cup_red,
            Vector3::new(ex, 0.008, 0.034),
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::new(0.074, 0.046, 0.074),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.glow_mushroom_cyan,
            Vector3::new(ex, 0.008, 0.036),
            Vector3::ZERO,
            Vector3::new(0.044, 0.044, 0.018),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.cup_red,
            Vector3::new(side * 0.112, 0.018, -0.050),
            Vector3::ZERO,
            Vector3::new(0.016, 0.022, 0.138),
            false,
        );
    }
    root
}

/// Build the dapper brass `AuctioneerMonocle` returning `(root, paddle_tag_pivot)`.
pub(super) fn build_auctioneer_monocle_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearAuctioneerMonocle");

    let ex = 0.058_f32;
    // Polished brass-and-gold auctioneer monocle over the left (+X) eye + glass lens.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.gold,
        Vector3::new(ex, 0.008, 0.026),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.118, 0.088, 0.118),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.space_glass,
        Vector3::new(ex, 0.008, 0.028),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.092, 0.012, 0.092),
        false,
    );
    // Delicate hanging brass monocle chain along left cheek.
    for i in 0..4 {
        let f = i as f32;
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.brass_trim,
            Vector3::new(0.116 + f * 0.004, -0.008 - f * 0.024, 0.018 - f * 0.014),
            Vector3::ZERO,
            Vector3::splat(0.016),
            false,
        );
    }
    // Slender brass brow-band arching across to a swinging golden LOT #1 auction paddle tag!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.brass_trim,
        Vector3::new(0.0, 0.058, 0.022),
        Vector3::ZERO,
        Vector3::new(0.19, 0.014, 0.016),
        false,
    );
    let mut paddle = Node3D::new_alloc();
    paddle.set_name("AuctioneerPaddleTagPivot");
    paddle.set_position(Vector3::new(-0.105, 0.056, 0.026));
    add_part(
        &mut paddle,
        &mesh_cache.cyl_8,
        &mats.wood_dark,
        Vector3::new(0.0, 0.036, 0.0),
        Vector3::ZERO,
        Vector3::new(0.018, 0.072, 0.018),
        false,
    );
    add_part(
        &mut paddle,
        &mesh_cache.cyl_12,
        &mats.gold,
        Vector3::new(0.0, 0.112, 0.0),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.115, 0.018, 0.115),
        true,
    );
    add_part(
        &mut paddle,
        &mesh_cache.cyl_12,
        &mats.porcelain_white,
        Vector3::new(0.0, 0.112, 0.008),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.088, 0.012, 0.088),
        false,
    );
    add_part(
        &mut paddle,
        &mesh_cache.box_unit,
        &mats.cup_red,
        Vector3::new(0.0, 0.112, 0.016),
        Vector3::ZERO,
        Vector3::new(0.018, 0.054, 0.008),
        false,
    );
    root.add_child(&paddle);
    (root, paddle)
}

/// Build the brass submarine `PeriscopeVisor` returning `(root, periscope_head_pivot)`.
pub(super) fn build_periscope_visor_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearPeriscopeVisor");

    // Heavy riveted antique-brass submarine diving mask housing + glowing cyan porthole glass!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.brass_trim,
        Vector3::new(0.0, 0.008, 0.016),
        Vector3::ZERO,
        Vector3::new(0.215, 0.105, 0.056),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.glass_cyan,
        Vector3::new(0.0, 0.008, 0.044),
        Vector3::ZERO,
        Vector3::new(0.175, 0.072, 0.016),
        false,
    );
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.gold,
            Vector3::new(side * 0.095, 0.046, 0.044),
            Vector3::ZERO,
            Vector3::splat(0.020),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.captain_navy,
            Vector3::new(side * 0.108, 0.008, -0.060),
            Vector3::ZERO,
            Vector3::new(0.018, 0.032, 0.155),
            false,
        );
    }
    // Tall brass telescoping periscope tube rising straight up above the forehead!
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.brass_trim,
        Vector3::new(0.0, 0.165, 0.016),
        Vector3::ZERO,
        Vector3::new(0.064, 0.25, 0.064),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.gold,
        Vector3::new(0.0, 0.125, 0.016),
        Vector3::ZERO,
        Vector3::new(0.082, 0.055, 0.082),
        false,
    );
    // Animated scanning twin-mirror submarine periscope hood at the summit!
    let mut head = Node3D::new_alloc();
    head.set_name("PeriscopeHeadPivot");
    head.set_position(Vector3::new(0.0, 0.295, 0.016));
    add_part(
        &mut head,
        &mesh_cache.box_unit,
        &mats.brass_trim,
        Vector3::new(0.0, 0.022, 0.022),
        Vector3::ZERO,
        Vector3::new(0.092, 0.088, 0.125),
        true,
    );
    add_part(
        &mut head,
        &mesh_cache.cyl_12,
        &mats.crystal_cyan,
        Vector3::new(0.0, 0.022, 0.084),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.070, 0.018, 0.070),
        false,
    );
    add_part(
        &mut head,
        &mesh_cache.torus_12x6,
        &mats.gold,
        Vector3::new(0.0, 0.022, 0.086),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.082, 0.052, 0.082),
        false,
    );
    root.add_child(&head);
    (root, head)
}

/// Build the iconic white cardboard retro `Cinema3DGlasses` with vivid RED left & CYAN right lenses!
pub(super) fn build_cinema_3d_glasses_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearCinema3DGlasses");

    // Crisp white die-cut cardboard cinema frame across the brow & nose bridge.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.porcelain_white,
        Vector3::new(0.0, 0.036, 0.022),
        Vector3::ZERO,
        Vector3::new(0.228, 0.024, 0.018),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.porcelain_white,
        Vector3::new(0.0, 0.008, 0.022),
        Vector3::ZERO,
        Vector3::new(0.034, 0.044, 0.018),
        false,
    );
    // Iconic vivid RED left lens (+X) & vivid CYAN right lens (-X) in crisp white cardboard rims!
    for (side, lens_mat) in [(1.0_f32, &mats.jetpack_red), (-1.0_f32, &mats.crystal_cyan)] {
        let ex = side * 0.062;
        // Cardboard outer bezel border + folded white side arm.
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.porcelain_white,
            Vector3::new(ex, 0.006, 0.020),
            Vector3::ZERO,
            Vector3::new(0.104, 0.072, 0.014),
            true,
        );
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            lens_mat,
            Vector3::new(ex, 0.006, 0.026),
            Vector3::ZERO,
            Vector3::new(0.082, 0.050, 0.012),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.cup_white,
            Vector3::new(side * 0.110, 0.012, -0.052),
            Vector3::ZERO,
            Vector3::new(0.012, 0.030, 0.140),
            false,
        );
        // Retro black cinema stripe accent printed on the cardboard arm.
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.eye_black,
            Vector3::new(side * 0.117, 0.012, -0.038),
            Vector3::ZERO,
            Vector3::new(0.006, 0.010, 0.076),
            false,
        );
    }
    root
}

/// Build the industrial flip-down `ArcWelderMask` returning `(root, welder_slit_pivot)`.
pub(super) fn build_arc_welder_mask_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearArcWelderMask");

    // Heavy curved dark-steel industrial welding shield with bolted cheek plates & yellow hazard bars.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, -0.008, 0.044),
        Vector3::new(-0.08, 0.0, 0.0),
        Vector3::new(0.24, 0.22, 0.046),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel,
        Vector3::new(0.0, 0.088, 0.024),
        Vector3::new(0.22, 0.0, 0.0),
        Vector3::new(0.23, 0.052, 0.095),
        true,
    );
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.steel_dark,
            Vector3::new(side * 0.118, -0.004, -0.015),
            Vector3::new(0.0, side * 0.18, 0.0),
            Vector3::new(0.028, 0.19, 0.125),
            true,
        );
        // Flip-down hinge knob + safety yellow stripe.
        add_part(
            &mut root,
            &mesh_cache.cyl_8,
            &mats.hard_hat_yellow,
            Vector3::new(side * 0.134, 0.018, -0.022),
            Vector3::new(0.0, 0.0, FRAC_PI_2),
            Vector3::new(0.052, 0.028, 0.052),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.hard_hat_yellow,
            Vector3::new(side * 0.085, -0.072, 0.070),
            Vector3::ZERO,
            Vector3::new(0.048, 0.020, 0.012),
            false,
        );
    }
    // Recessed welding filter bezel + animated blazing electric-blue plasma arc slit!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.collar_silver,
        Vector3::new(0.0, 0.016, 0.068),
        Vector3::ZERO,
        Vector3::new(0.185, 0.062, 0.018),
        false,
    );
    let mut slit = Node3D::new_alloc();
    slit.set_name("ArcWelderSlitPivot");
    slit.set_position(Vector3::new(0.0, 0.016, 0.078));
    add_part(
        &mut slit,
        &mesh_cache.box_unit,
        &mats.crystal_cyan,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(0.156, 0.034, 0.012),
        false,
    );
    add_part(
        &mut slit,
        &mesh_cache.box_unit,
        &mats.lamp_glow,
        Vector3::new(0.0, 0.0, 0.006),
        Vector3::ZERO,
        Vector3::new(0.115, 0.014, 0.008),
        false,
    );
    root.add_child(&slit);
    (root, slit)
}

/// Build the ornate gold Victorian telescoping `OperaSniperGlasses` with slender side handle.
pub(super) fn build_opera_sniper_glasses_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearOperaSniperGlasses");

    // Ornate golden bridge & central focus thumb-wheel!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.gold,
        Vector3::new(0.0, 0.010, 0.056),
        Vector3::ZERO,
        Vector3::new(0.064, 0.018, 0.042),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.brass_trim,
        Vector3::new(0.0, 0.018, 0.056),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.036, 0.048, 0.036),
        false,
    );
    // Twin telescoping mother-of-pearl & brass opera binocular barrels extending forward (+Z)!
    for side in [-1.0_f32, 1.0_f32] {
        let ex = side * 0.062;
        add_part(
            &mut root,
            &mesh_cache.cyl_12,
            &mats.porcelain_white,
            Vector3::new(ex, 0.008, 0.048),
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::new(0.088, 0.085, 0.088),
            true,
        );
        add_part(
            &mut root,
            &mesh_cache.cyl_12,
            &mats.gold,
            Vector3::new(ex, 0.008, 0.112),
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::new(0.104, 0.056, 0.104),
            true,
        );
        add_part(
            &mut root,
            &mesh_cache.torus_12x6,
            &mats.brass_trim,
            Vector3::new(ex, 0.008, 0.140),
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::new(0.110, 0.055, 0.110),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.cyl_12,
            &mats.glass_cyan,
            Vector3::new(ex, 0.008, 0.142),
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::new(0.086, 0.012, 0.086),
            false,
        );
    }
    // Iconic slender gilded lorgnette opera handle angling down-right (-X side)!
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.gold,
        Vector3::new(-0.145, -0.075, 0.068),
        Vector3::new(0.0, 0.0, -0.45),
        Vector3::new(0.022, 0.21, 0.022),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.porcelain_white,
        Vector3::new(-0.192, -0.172, 0.068),
        Vector3::ZERO,
        Vector3::splat(0.044),
        false,
    );
    root
}

/// Build the fluffy bubbly white `SudsFoamBeard` returning `(root, suds_cluster_pivot)`.
pub(super) fn build_suds_foam_beard_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearSudsFoamBeard");

    // Firehose-red brass-rimmed suds nozzle clips anchoring on either cheek.
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.cyl_8,
            &mats.cup_red,
            Vector3::new(side * 0.095, -0.032, 0.036),
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::new(0.042, 0.056, 0.042),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.brass_trim,
            Vector3::new(side * 0.105, -0.024, -0.042),
            Vector3::ZERO,
            Vector3::new(0.014, 0.020, 0.130),
            false,
        );
    }
    // Animated lush puffy bubbly soap-suds beard hanging luxuriously beneath the chin!
    let mut suds = Node3D::new_alloc();
    suds.set_name("SudsFoamBeardPivot");
    suds.set_position(Vector3::new(0.0, -0.055, 0.060));
    const BUBBLES: [([f32; 3], f32, usize); 11] = [
        ([0.0, -0.010, 0.018], 0.115, 0),
        ([-0.068, 0.004, 0.008], 0.092, 1),
        ([0.068, 0.004, 0.008], 0.092, 0),
        ([-0.048, -0.068, 0.022], 0.094, 0),
        ([0.048, -0.068, 0.022], 0.094, 1),
        ([0.0, -0.092, 0.028], 0.105, 0),
        ([0.0, -0.152, 0.022], 0.084, 1),
        ([-0.088, -0.042, -0.002], 0.066, 2),
        ([0.088, -0.042, -0.002], 0.066, 2),
        ([-0.032, -0.128, 0.042], 0.052, 3),
        ([0.040, -0.028, 0.060], 0.046, 3),
    ];
    for (p, s, m_idx) in BUBBLES {
        let mat = match m_idx {
            0 => &mats.porcelain_white,
            1 => &mats.cup_white,
            2 => &mats.space_glass,
            _ => &mats.crystal_cyan,
        };
        add_part(
            &mut suds,
            &mesh_cache.sphere_12x6,
            mat,
            Vector3::new(p[0], p[1], p[2]),
            Vector3::ZERO,
            Vector3::splat(s),
            m_idx < 2,
        );
    }
    root.add_child(&suds);
    (root, suds)
}

/// Build the hypnotic spiral `HypnoParadeSpecs` returning `(root, [left_swirl, right_swirl])`.
pub(super) fn build_hypno_parade_specs_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, [Gd<Node3D>; 2]) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearHypnoParadeSpecs");

    // Showy golden marching-band nose bridge & purple spectacle frames.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.gold,
        Vector3::new(0.0, 0.010, 0.020),
        Vector3::ZERO,
        Vector3::new(0.052, 0.018, 0.018),
        false,
    );

    let build_eye = |root_node: &mut Gd<Node3D>, side: f32, name: &str| -> Gd<Node3D> {
        let ex = side * 0.062;
        add_part(
            root_node,
            &mesh_cache.torus_12x6,
            &mats.musician_purple,
            Vector3::new(ex, 0.008, 0.022),
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::new(0.128, 0.088, 0.128),
            true,
        );
        add_part(
            root_node,
            &mesh_cache.box_unit,
            &mats.gold,
            Vector3::new(side * 0.112, 0.010, -0.052),
            Vector3::ZERO,
            Vector3::new(0.014, 0.020, 0.138),
            false,
        );
        // Animated spinning hypnotic concentric black-white-magenta spiral disc!
        let mut swirl = Node3D::new_alloc();
        swirl.set_name(name);
        swirl.set_position(Vector3::new(ex, 0.008, 0.028));
        add_part(
            &mut swirl,
            &mesh_cache.cyl_12,
            &mats.porcelain_white,
            Vector3::ZERO,
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::new(0.104, 0.014, 0.104),
            false,
        );
        add_part(
            &mut swirl,
            &mesh_cache.torus_12x6,
            &mats.eye_black,
            Vector3::new(0.0, 0.0, 0.008),
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::new(0.088, 0.036, 0.088),
            false,
        );
        add_part(
            &mut swirl,
            &mesh_cache.torus_12x6,
            &mats.shopper_pink,
            Vector3::new(0.0, 0.0, 0.010),
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::new(0.054, 0.034, 0.054),
            false,
        );
        // Asymmetric spiral S-spoke bars so the spinning hypnosis reads unmistakably!
        add_part(
            &mut swirl,
            &mesh_cache.box_unit,
            &mats.eye_black,
            Vector3::new(0.014, 0.012, 0.012),
            Vector3::new(0.0, 0.0, 0.65),
            Vector3::new(0.064, 0.014, 0.008),
            false,
        );
        add_part(
            &mut swirl,
            &mesh_cache.sphere_12x6,
            &mats.crystal_amethyst,
            Vector3::new(0.0, 0.0, 0.013),
            Vector3::ZERO,
            Vector3::new(0.024, 0.024, 0.012),
            false,
        );
        root_node.add_child(&swirl);
        swirl
    };

    let swirl_l = build_eye(&mut root, 1.0, "HypnoSwirlL");
    let swirl_r = build_eye(&mut root, -1.0, "HypnoSwirlR");
    (root, [swirl_l, swirl_r])
}

/// Build the tactical quad-tube `ThermalLockNvgs` returning `(root, nvg_optics_pivot)`.
pub(super) fn build_thermal_lock_nvgs_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearThermalLockNvgs");

    // Matte-charcoal tactical helmet shroud bridge & head straps.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.048, 0.026),
        Vector3::ZERO,
        Vector3::new(0.225, 0.036, 0.060),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.asphalt,
        Vector3::new(0.0, 0.072, 0.002),
        Vector3::ZERO,
        Vector3::new(0.115, 0.042, 0.078),
        false,
    );
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.asphalt,
            Vector3::new(side * 0.112, 0.032, -0.058),
            Vector3::ZERO,
            Vector3::new(0.018, 0.032, 0.155),
            false,
        );
    }
    // Iconic panoramic quad-tube military night-vision optics cluster with pulsing green lenses!
    let mut optics = Node3D::new_alloc();
    optics.set_name("ThermalNvgOpticsPivot");
    optics.set_position(Vector3::new(0.0, 0.012, 0.045));
    const TUBES: [(f32, f32, f32, f32); 4] = [
        (-0.092, 0.004, -0.22, 0.064),
        (-0.034, 0.002, -0.04, 0.070),
        (0.034, 0.002, 0.04, 0.070),
        (0.092, 0.004, 0.22, 0.064),
    ];
    for (tx, ty, yaw, diam) in TUBES {
        add_part(
            &mut optics,
            &mesh_cache.cyl_12,
            &mats.steel_dark,
            Vector3::new(tx, ty, 0.026),
            Vector3::new(FRAC_PI_2, yaw, 0.0),
            Vector3::new(diam, 0.110, diam),
            true,
        );
        // Glowing tactical phosphor-green night-vision front objective lens & bezel!
        add_part(
            &mut optics,
            &mesh_cache.torus_12x6,
            &mats.foliage_meadow,
            Vector3::new(tx + yaw.sin() * 0.056, ty, 0.026 + yaw.cos() * 0.056),
            Vector3::new(FRAC_PI_2, yaw, 0.0),
            Vector3::new(diam * 0.96, 0.045, diam * 0.96),
            false,
        );
        add_part(
            &mut optics,
            &mesh_cache.sphere_12x6,
            &mats.glow_mushroom_cyan,
            Vector3::new(tx + yaw.sin() * 0.058, ty, 0.026 + yaw.cos() * 0.058),
            Vector3::ZERO,
            Vector3::new(diam * 0.74, diam * 0.74, 0.024),
            false,
        );
    }
    root.add_child(&optics);
    (root, optics)
}

// ---------------------------------------------------------------------------
// Back Slot Builders (First 5 — indices 120..125) — attached to `rig.back_socket`
// ---------------------------------------------------------------------------

/// Build the acrobat `SeesawPlankPack` returning `(root, seesaw_plank_pivot)`.
pub(super) fn build_seesaw_plank_pack_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearSeesawPlankPack");

    // Dark-steel backpack mounting strap & prominent golden-brass triangular fulcrum!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.04, 0.04),
        Vector3::ZERO,
        Vector3::new(0.28, 0.24, 0.07),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cone_10,
        &mats.brass_trim,
        Vector3::new(0.0, 0.05, -0.055),
        Vector3::new(-FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.18, 0.16, 0.16),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.gold,
        Vector3::new(0.0, 0.05, -0.115),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.076, 0.068, 0.076),
        false,
    );
    // Animated rocking red-and-yellow striped acrobat seesaw plank across the back!
    let mut plank = Node3D::new_alloc();
    plank.set_name("SeesawPlankPivot");
    plank.set_position(Vector3::new(0.0, 0.05, -0.135));
    add_part(
        &mut plank,
        &mesh_cache.box_unit,
        &mats.hard_hat_yellow,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(0.66, 0.095, 0.042),
        true,
    );
    for sx in [-0.24_f32, -0.08, 0.08, 0.24] {
        add_part(
            &mut plank,
            &mesh_cache.box_unit,
            &mats.cup_red,
            Vector3::new(sx, 0.0, -0.008),
            Vector3::ZERO,
            Vector3::new(0.072, 0.098, 0.036),
            false,
        );
    }
    // End grip handles & spring launch bumpers at both tips.
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut plank,
            &mesh_cache.cyl_8,
            &mats.mirror_chrome,
            Vector3::new(side * 0.28, 0.065, -0.025),
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::new(0.024, 0.065, 0.024),
            false,
        );
        add_part(
            &mut plank,
            &mesh_cache.sphere_12x6,
            &mats.hoard_glow,
            Vector3::new(side * 0.33, 0.0, -0.015),
            Vector3::ZERO,
            Vector3::splat(0.052),
            false,
        );
    }
    root.add_child(&plank);
    (root, plank)
}

/// Build the industrial `ConveyorBeltPack` returning `(root, conveyor_roller_pivot)`.
pub(super) fn build_conveyor_belt_pack_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearConveyorBeltPack");

    // Heavy factory safety-yellow dispenser side-plates & dark steel mounting frame.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.05, 0.03),
        Vector3::ZERO,
        Vector3::new(0.32, 0.30, 0.08),
        true,
    );
    for side in [-0.175_f32, 0.175] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.hard_hat_yellow,
            Vector3::new(side, 0.06, -0.075),
            Vector3::ZERO,
            Vector3::new(0.042, 0.28, 0.24),
            true,
        );
        add_part(
            &mut root,
            &mesh_cache.cyl_12,
            &mats.mirror_chrome,
            Vector3::new(side * 1.10, 0.06, -0.095),
            Vector3::new(0.0, 0.0, FRAC_PI_2),
            Vector3::new(0.088, 0.028, 0.088),
            false,
        );
    }
    // Lower chrome output feed lip & glowing cyan speed indicator bar.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.collar_silver,
        Vector3::new(0.0, -0.095, -0.115),
        Vector3::ZERO,
        Vector3::new(0.32, 0.036, 0.14),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.crystal_cyan,
        Vector3::new(0.0, 0.185, -0.075),
        Vector3::ZERO,
        Vector3::new(0.28, 0.026, 0.044),
        false,
    );
    // Animated spinning striped rubber conveyor-belt roller spool!
    let mut roller = Node3D::new_alloc();
    roller.set_name("ConveyorBeltRollerPivot");
    roller.set_position(Vector3::new(0.0, 0.06, -0.095));
    add_part(
        &mut roller,
        &mesh_cache.cyl_12,
        &mats.asphalt,
        Vector3::ZERO,
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(0.23, 0.30, 0.23),
        true,
    );
    for i in 0..6 {
        let ang = (i as f32 / 6.0) * TAU;
        add_part(
            &mut roller,
            &mesh_cache.box_unit,
            &mats.road_stripe_yellow,
            Vector3::new(0.0, ang.sin() * 0.115, ang.cos() * 0.115),
            Vector3::new(-ang, 0.0, 0.0),
            Vector3::new(0.27, 0.024, 0.016),
            false,
        );
    }
    root.add_child(&roller);
    (root, roller)
}

/// Build the gleaming retro `ChromeToasterPack` returning `(root, toast_slices_pivot)`.
pub(super) fn build_chrome_toaster_pack_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearChromeToasterPack");

    // Gleaming rounded mirror-chrome 2-slot retro toaster chassis & glossy black trim base!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.mirror_chrome,
        Vector3::new(0.0, 0.055, -0.055),
        Vector3::ZERO,
        Vector3::new(0.32, 0.25, 0.23),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.mirror_chrome,
        Vector3::new(0.0, 0.175, -0.055),
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(0.21, 0.32, 0.21),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.eye_black,
        Vector3::new(0.0, -0.072, -0.055),
        Vector3::ZERO,
        Vector3::new(0.35, 0.044, 0.26),
        true,
    );
    // Side red pop-lever knob & glowing orange heating-coil slots!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.cup_red,
        Vector3::new(0.182, 0.085, -0.055),
        Vector3::ZERO,
        Vector3::new(0.054, 0.036, 0.054),
        false,
    );
    for sz in [-0.015_f32, -0.095] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.glow_mushroom_amber,
            Vector3::new(0.0, 0.220, sz),
            Vector3::ZERO,
            Vector3::new(0.25, 0.020, 0.040),
            false,
        );
    }
    // Animated bouncing TWO golden buttered toast slices peeking cheerfully out of the slots!
    let mut toast = Node3D::new_alloc();
    toast.set_name("ToasterToastSlicesPivot");
    toast.set_position(Vector3::new(0.0, 0.255, -0.055));
    for sz in [-0.040_f32, 0.040] {
        // Golden toasted bread square + darker brown crust + melty square yellow butter pat!
        add_part(
            &mut toast,
            &mesh_cache.box_unit,
            &mats.straw_hat,
            Vector3::new(0.0, 0.035, sz),
            Vector3::ZERO,
            Vector3::new(0.21, 0.16, 0.026),
            true,
        );
        add_part(
            &mut toast,
            &mesh_cache.box_unit,
            &mats.wood_plank,
            Vector3::new(0.0, 0.118, sz),
            Vector3::ZERO,
            Vector3::new(0.222, 0.022, 0.030),
            false,
        );
        add_part(
            &mut toast,
            &mesh_cache.box_unit,
            &mats.skate_yellow,
            Vector3::new(0.018, 0.052, sz - 0.014),
            Vector3::new(0.0, 0.0, 0.22),
            Vector3::new(0.068, 0.056, 0.012),
            false,
        );
    }
    root.add_child(&toast);
    (root, toast)
}

/// Build the colorful diamond `StuntKitePack` returning `(root, stunt_kite_pivot)`.
pub(super) fn build_stunt_kite_pack_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearStuntKitePack");

    // Compact twin-handle kite-reel harness strapped to the back.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.captain_navy,
        Vector3::new(0.0, 0.04, 0.03),
        Vector3::ZERO,
        Vector3::new(0.26, 0.22, 0.08),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.collar_silver,
        Vector3::new(0.0, 0.16, -0.05),
        Vector3::new(-0.48, 0.0, 0.0),
        Vector3::new(0.026, 0.24, 0.026),
        false,
    );
    // Animated soaring colorful diamond stunt-kite parasail with ribbon streamer tails!
    let mut kite = Node3D::new_alloc();
    kite.set_name("StuntKiteParasailPivot");
    kite.set_position(Vector3::new(0.0, 0.26, -0.14));
    kite.set_rotation(Vector3::new(-0.38, 0.0, 0.0));
    // Bold 4-quadrant diamond stunt kite canopy + dark carbon cross-spars!
    add_part(
        &mut kite,
        &mesh_cache.box_unit,
        &mats.cup_red,
        Vector3::new(-0.075, 0.075, 0.0),
        Vector3::new(0.0, 0.0, FRAC_PI_4),
        Vector3::new(0.21, 0.21, 0.022),
        true,
    );
    add_part(
        &mut kite,
        &mesh_cache.box_unit,
        &mats.skate_yellow,
        Vector3::new(0.075, 0.075, 0.0),
        Vector3::new(0.0, 0.0, FRAC_PI_4),
        Vector3::new(0.21, 0.21, 0.022),
        true,
    );
    add_part(
        &mut kite,
        &mesh_cache.box_unit,
        &mats.trampoline_blue,
        Vector3::new(-0.075, -0.065, 0.0),
        Vector3::new(0.0, 0.0, FRAC_PI_4),
        Vector3::new(0.18, 0.18, 0.022),
        true,
    );
    add_part(
        &mut kite,
        &mesh_cache.box_unit,
        &mats.shopper_pink,
        Vector3::new(0.075, -0.065, 0.0),
        Vector3::new(0.0, 0.0, FRAC_PI_4),
        Vector3::new(0.18, 0.18, 0.022),
        true,
    );
    // Crossed carbon kite spars.
    add_part(
        &mut kite,
        &mesh_cache.cyl_8,
        &mats.eye_black,
        Vector3::new(0.0, 0.01, -0.016),
        Vector3::ZERO,
        Vector3::new(0.018, 0.56, 0.018),
        false,
    );
    add_part(
        &mut kite,
        &mesh_cache.cyl_8,
        &mats.eye_black,
        Vector3::new(0.0, 0.04, -0.016),
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(0.018, 0.48, 0.018),
        false,
    );
    // Twin colorful fluttering kite streamer tails with bow ribbons!
    for (idx, sx) in [-0.085_f32, 0.085].iter().enumerate() {
        let tail_mat = if idx == 0 {
            &mats.hoard_glow
        } else {
            &mats.crystal_cyan
        };
        add_part(
            &mut kite,
            &mesh_cache.box_unit,
            tail_mat,
            Vector3::new(*sx, -0.29, -0.025),
            Vector3::new(0.14, 0.0, sx * 1.4),
            Vector3::new(0.026, 0.24, 0.010),
            false,
        );
        add_part(
            &mut kite,
            &mesh_cache.box_unit,
            &mats.shopper_pink,
            Vector3::new(*sx * 1.25, -0.34, -0.036),
            Vector3::new(0.0, 0.0, FRAC_PI_4),
            Vector3::new(0.056, 0.024, 0.012),
            false,
        );
    }
    root.add_child(&kite);
    (root, kite)
}

/// Build the dual-drum `ZiplineSpoolPack` returning `(root, zipline_reels_pivot)`.
pub(super) fn build_zipline_spool_pack_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearZiplineSpoolPack");

    // Heavy industrial steel mounting chassis + overhead brass pulley trolley & handlebar!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.04, 0.035),
        Vector3::ZERO,
        Vector3::new(0.32, 0.26, 0.08),
        true,
    );
    // Overhead brass zipline trolley hook + yellow pulley wheel + twin rubber grips!
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.brass_trim,
        Vector3::new(0.0, 0.225, -0.055),
        Vector3::ZERO,
        Vector3::new(0.034, 0.16, 0.034),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.gold,
        Vector3::new(0.0, 0.315, -0.055),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.135, 0.085, 0.135),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.eye_black,
        Vector3::new(0.0, 0.215, -0.055),
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(0.034, 0.28, 0.034),
        false,
    );
    // Animated spinning twin steel cable reel drums with glowing cyan cable coils!
    let mut reels = Node3D::new_alloc();
    reels.set_name("ZiplineReelsPivot");
    reels.set_position(Vector3::new(0.0, 0.04, -0.085));
    for side in [-0.115_f32, 0.115] {
        add_part(
            &mut reels,
            &mesh_cache.cyl_12,
            &mats.steel,
            Vector3::new(side, 0.0, 0.0),
            Vector3::new(0.0, 0.0, FRAC_PI_2),
            Vector3::new(0.175, 0.115, 0.175),
            true,
        );
        add_part(
            &mut reels,
            &mesh_cache.torus_12x6,
            &mats.crystal_cyan,
            Vector3::new(side, 0.0, 0.0),
            Vector3::new(0.0, 0.0, FRAC_PI_2),
            Vector3::new(0.185, 0.095, 0.185),
            false,
        );
        for flange in [-0.060_f32, 0.060] {
            add_part(
                &mut reels,
                &mesh_cache.cyl_12,
                &mats.hard_hat_yellow,
                Vector3::new(side + flange, 0.0, 0.0),
                Vector3::new(0.0, 0.0, FRAC_PI_2),
                Vector3::new(0.215, 0.018, 0.215),
                false,
            );
        }
    }
    root.add_child(&reels);
    (root, reels)
}
