//! Low-poly 3D wearable attachment builders for Pack 3A wearables (indices `50..75`:
//! 10 Head + 10 Face + first 5 Back wearables) (GDExtension bridge).
//!
//! Every attachment mesh and material is sourced exclusively from [`MeshCache`] and
//! [`MaterialPalette`] (zero inline `StandardMaterial3D` or procedural `*Mesh` allocations,
//! zero runtime `.unwrap()`/`.expect()`).

use crate::player::gear::visuals::add_part;
use crate::world::materials::MaterialPalette;
use crate::world::mesh_cache::MeshCache;
use godot::classes::Node3D;
use godot::prelude::*;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, TAU};

// ---------------------------------------------------------------------------
// Head Slot Builders (10 — indices 50..60) — attached to `rig.head_socket`
// ---------------------------------------------------------------------------

/// Build the crimson-and-chrome `NanoNoodleHelmet` returning `(root, ant_orbit_pivot)`.
pub(super) fn build_nano_noodle_helmet_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearNanoNoodleHelmet");

    // Sleek crimson sub-atomic helmet dome & brushed-chrome center ridge.
    add_part(
        &mut root,
        &mesh_cache.sphere_16x8,
        &mats.jetpack_red,
        Vector3::new(0.0, 0.085, -0.005),
        Vector3::ZERO,
        Vector3::new(0.39, 0.27, 0.41),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.mirror_chrome,
        Vector3::new(0.0, 0.195, 0.010),
        Vector3::new(0.08, 0.0, 0.0),
        Vector3::new(0.068, 0.056, 0.34),
        true,
    );
    // Dark steel brow & side temple cheek pods.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.steel_dark,
        Vector3::new(0.0, 0.024, 0.0),
        Vector3::ZERO,
        Vector3::new(0.37, 0.16, 0.39),
        false,
    );
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.cyl_12,
            &mats.mirror_chrome,
            Vector3::new(side * 0.188, 0.055, 0.010),
            Vector3::new(0.0, 0.0, FRAC_PI_2),
            Vector3::new(0.105, 0.045, 0.105),
            false,
        );
        // Swept chrome ant-sensor antennae with glowing cyan micro-bulbs.
        add_part(
            &mut root,
            &mesh_cache.cyl_8,
            &mats.collar_silver,
            Vector3::new(side * 0.115, 0.235, 0.090),
            Vector3::new(0.45, 0.0, -side * 0.36),
            Vector3::new(0.020, 0.18, 0.020),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.crystal_cyan,
            Vector3::new(side * 0.148, 0.310, 0.132),
            Vector3::ZERO,
            Vector3::splat(0.044),
            false,
        );
    }
    // Glowing cyan sub-atomic brow optic strip.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.crystal_cyan,
        Vector3::new(0.0, 0.075, 0.185),
        Vector3::ZERO,
        Vector3::new(0.22, 0.048, 0.036),
        false,
    );
    // Animated orbiting sub-atomic electron rings hovering above the crown.
    let mut orbit = Node3D::new_alloc();
    orbit.set_name("NanoAtomOrbitPivot");
    orbit.set_position(Vector3::new(0.0, 0.295, 0.0));
    add_part(
        &mut orbit,
        &mesh_cache.torus_12x6,
        &mats.crystal_cyan,
        Vector3::ZERO,
        Vector3::new(0.45, 0.0, 0.35),
        Vector3::new(0.24, 0.07, 0.24),
        false,
    );
    add_part(
        &mut orbit,
        &mesh_cache.torus_12x6,
        &mats.hoard_glow,
        Vector3::ZERO,
        Vector3::new(-0.45, 0.0, -0.35),
        Vector3::new(0.22, 0.065, 0.22),
        false,
    );
    add_part(
        &mut orbit,
        &mesh_cache.sphere_12x6,
        &mats.crystal_cyan,
        Vector3::new(0.11, 0.02, 0.0),
        Vector3::ZERO,
        Vector3::splat(0.036),
        false,
    );
    root.add_child(&orbit);
    (root, orbit)
}

/// Build the navy ninja `ShadowDookHeadband` with riveted chrome forehead plate & twin cloth tails.
pub(super) fn build_shadow_dook_headband_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearShadowDookHeadband");

    // Deep indigo-navy shinobi fabric wrap hugging the brow.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.captain_navy,
        Vector3::new(0.0, 0.030, 0.0),
        Vector3::ZERO,
        Vector3::new(0.36, 0.28, 0.37),
        true,
    );
    // Gleaming curved brushed-chrome shinobi forehead plate + 4 corner rivets.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.mirror_chrome,
        Vector3::new(0.0, 0.042, 0.168),
        Vector3::new(-0.08, 0.0, 0.0),
        Vector3::new(0.185, 0.072, 0.024),
        true,
    );
    for sx in [-0.074_f32, 0.074] {
        for sy in [0.022_f32, 0.062] {
            add_part(
                &mut root,
                &mesh_cache.sphere_12x6,
                &mats.steel_dark,
                Vector3::new(sx, sy, 0.180),
                Vector3::ZERO,
                Vector3::splat(0.016),
                false,
            );
        }
    }
    // Ferret-village swirl crest etched in cyan & gold at center of plate.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.crystal_cyan,
        Vector3::new(0.0, 0.042, 0.182),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.046, 0.032, 0.046),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.gold,
        Vector3::new(0.0, 0.042, 0.184),
        Vector3::ZERO,
        Vector3::splat(0.020),
        false,
    );
    // Rear cloth knot & twin dramatic swept-back fluttering ninja headband tails.
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.captain_navy,
        Vector3::new(0.0, 0.032, -0.175),
        Vector3::ZERO,
        Vector3::splat(0.074),
        false,
    );
    for (side, pitch, yaw, len) in [
        (-1.0_f32, -0.26_f32, -0.28_f32, 0.28_f32),
        (1.0_f32, -0.10_f32, 0.34_f32, 0.32_f32),
    ] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.captain_navy,
            Vector3::new(side * 0.075, 0.015, -0.285),
            Vector3::new(pitch, yaw, side * 0.18),
            Vector3::new(0.056, 0.016, len),
            true,
        );
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.guard_blue,
            Vector3::new(side * 0.112, -0.008, -0.370),
            Vector3::new(pitch - 0.10, yaw, side * 0.24),
            Vector3::new(0.044, 0.014, 0.11),
            false,
        );
    }
    root
}

/// Build the copper-coil `TeslaStaticHelmet` returning `(root, coil_orb_pivot)`.
pub(super) fn build_tesla_static_helmet_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearTeslaStaticHelmet");

    // Dark-steel insulated mad-scientist skullcap + brushed-brass rim.
    add_part(
        &mut root,
        &mesh_cache.sphere_16x8,
        &mats.steel_dark,
        Vector3::new(0.0, 0.068, 0.0),
        Vector3::ZERO,
        Vector3::new(0.36, 0.22, 0.36),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.brass_trim,
        Vector3::new(0.0, 0.025, 0.0),
        Vector3::ZERO,
        Vector3::new(0.38, 0.16, 0.38),
        false,
    );
    // Side ear-cup capacitor drums with glowing cyan spark pips.
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.cyl_12,
            &mats.steel,
            Vector3::new(side * 0.185, 0.048, 0.0),
            Vector3::new(0.0, 0.0, FRAC_PI_2),
            Vector3::new(0.11, 0.055, 0.11),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.crystal_cyan,
            Vector3::new(side * 0.220, 0.048, 0.0),
            Vector3::ZERO,
            Vector3::splat(0.044),
            false,
        );
    }
    // Central copper-wound Tesla secondary coil tower + white porcelain insulator rings.
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.brass_trim,
        Vector3::new(0.0, 0.235, 0.0),
        Vector3::ZERO,
        Vector3::new(0.088, 0.21, 0.088),
        true,
    );
    for (i, ry) in [0.165_f32, 0.210, 0.255, 0.300].iter().enumerate() {
        let ring_mat = if i % 2 == 0 {
            &mats.gold
        } else {
            &mats.porcelain_white
        };
        let scale_r = 0.185 - i as f32 * 0.016;
        add_part(
            &mut root,
            &mesh_cache.torus_12x6,
            ring_mat,
            Vector3::new(0.0, *ry, 0.0),
            Vector3::ZERO,
            Vector3::new(scale_r, 0.12, scale_r),
            false,
        );
    }
    // Animated top chrome toroid terminal & crackling cyan plasma spark-orb pivot.
    let mut orb = Node3D::new_alloc();
    orb.set_name("TeslaCoilOrbPivot");
    orb.set_position(Vector3::new(0.0, 0.375, 0.0));
    add_part(
        &mut orb,
        &mesh_cache.torus_12x6,
        &mats.mirror_chrome,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(0.24, 0.22, 0.24),
        true,
    );
    add_part(
        &mut orb,
        &mesh_cache.sphere_12x6,
        &mats.crystal_cyan,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::splat(0.115),
        false,
    );
    for i in 0..3 {
        let ang = (i as f32 / 3.0) * TAU;
        add_part(
            &mut orb,
            &mesh_cache.box_unit,
            &mats.lamp_glow,
            Vector3::new(ang.cos() * 0.13, 0.045, ang.sin() * 0.13),
            Vector3::new(0.45, ang, 0.55),
            Vector3::new(0.018, 0.095, 0.018),
            false,
        );
    }
    root.add_child(&orb);
    (root, orb)
}

/// Build the vibrant red-comb `RoosterCrown` with scalloped fleshy crest, feather band & wattles.
pub(super) fn build_rooster_crown_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearRoosterCrown");

    // Fluffy white rooster-feather headband wrapping the crown.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.chicken_white,
        Vector3::new(0.0, 0.028, 0.0),
        Vector3::ZERO,
        Vector3::new(0.35, 0.20, 0.36),
        true,
    );
    // 5 bold plump crimson scalloped rooster-comb lobes sweeping front-to-back down the crest!
    const COMB_LOBES: [(f32, f32, f32, f32, f32); 5] = [
        (0.115, 0.125, 0.18, 0.135, 0.082),
        (0.048, 0.168, 0.06, 0.185, 0.092),
        (-0.025, 0.182, -0.10, 0.195, 0.095),
        (-0.098, 0.155, -0.28, 0.165, 0.086),
        (-0.160, 0.112, -0.48, 0.125, 0.074),
    ];
    for (lz, ly, pitch, h, w) in COMB_LOBES {
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.chicken_comb,
            Vector3::new(0.0, ly, lz),
            Vector3::new(pitch, 0.0, 0.0),
            Vector3::new(w * 0.72, h, w),
            true,
        );
    }
    // Cute golden-orange rooster beak emblem at front + twin dangling crimson wattle drops!
    add_part(
        &mut root,
        &mesh_cache.cone_10,
        &mats.chicken_beak,
        Vector3::new(0.0, 0.046, 0.198),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.062, 0.090, 0.056),
        false,
    );
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.chicken_comb,
            Vector3::new(side * 0.155, -0.015, 0.045),
            Vector3::new(0.0, 0.0, side * 0.20),
            Vector3::new(0.048, 0.088, 0.042),
            false,
        );
    }
    root
}

/// Build the wide colorful fiesta-striped `PinataSombrero` with hanging pom-pom tassels.
pub(super) fn build_pinata_sombrero_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearPinataSombrero");

    // Wide festive fiesta sombrero brim with upturned colorful outer lip.
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.straw_hat,
        Vector3::new(0.0, 0.025, 0.0),
        Vector3::ZERO,
        Vector3::new(0.68, 0.032, 0.68),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.shopper_pink,
        Vector3::new(0.0, 0.042, 0.0),
        Vector3::ZERO,
        Vector3::new(0.69, 0.16, 0.69),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.crystal_cyan,
        Vector3::new(0.0, 0.044, 0.0),
        Vector3::ZERO,
        Vector3::new(0.52, 0.09, 0.52),
        false,
    );
    // Tall colorful striped papier-mache sombrero crown with layered fiesta bands.
    add_part(
        &mut root,
        &mesh_cache.cone_10,
        &mats.carnival_stripe,
        Vector3::new(0.0, 0.195, 0.0),
        Vector3::ZERO,
        Vector3::new(0.32, 0.34, 0.32),
        true,
    );
    for (i, (ry, r)) in [(0.085_f32, 0.33_f32), (0.165, 0.26), (0.245, 0.19)]
        .iter()
        .enumerate()
    {
        let band_mat = match i {
            0 => &mats.skate_yellow,
            1 => &mats.foliage_meadow,
            _ => &mats.musician_purple,
        };
        add_part(
            &mut root,
            &mesh_cache.torus_12x6,
            band_mat,
            Vector3::new(0.0, *ry, 0.0),
            Vector3::ZERO,
            Vector3::new(*r, 0.11, *r),
            false,
        );
    }
    // 8 cheerful multicolored dangling pom-pom balls around the sombrero brim!
    for i in 0..8 {
        let ang = (i as f32 / 8.0) * TAU;
        let pom_mat = match i % 4 {
            0 => &mats.skate_yellow,
            1 => &mats.trampoline_blue,
            2 => &mats.cup_red,
            _ => &mats.foliage_meadow,
        };
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            pom_mat,
            Vector3::new(ang.sin() * 0.34, 0.004, ang.cos() * 0.34),
            Vector3::ZERO,
            Vector3::splat(0.056),
            false,
        );
    }
    // Crown piñata star-cones bursting from the top!
    add_part(
        &mut root,
        &mesh_cache.cone_10,
        &mats.gold,
        Vector3::new(0.0, 0.375, 0.0),
        Vector3::ZERO,
        Vector3::new(0.072, 0.11, 0.072),
        false,
    );
    root
}

/// Build the blue-and-white striped railroad `ConductorCap` with brass emblem & side steam-whistle.
pub(super) fn build_conductor_cap_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearConductorCap");

    // Iconic puffed striped denim engineer crown (alternating denim blue & crisp white stripes).
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.farmer_overalls,
        Vector3::new(0.0, 0.108, -0.008),
        Vector3::ZERO,
        Vector3::new(0.36, 0.165, 0.36),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_16x8,
        &mats.guard_blue,
        Vector3::new(0.0, 0.175, -0.008),
        Vector3::ZERO,
        Vector3::new(0.38, 0.10, 0.38),
        true,
    );
    // Crisp white vertical hickory-stripe ribs wrapping the crown.
    for i in 0..8 {
        let ang = (i as f32 / 8.0) * TAU;
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.cup_white,
            Vector3::new(ang.sin() * 0.178, 0.112, -0.008 + ang.cos() * 0.178),
            Vector3::new(0.0, ang, 0.0),
            Vector3::new(0.022, 0.145, 0.016),
            false,
        );
    }
    // Navy cap band + forward railroad visor bill.
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.captain_navy,
        Vector3::new(0.0, 0.032, -0.004),
        Vector3::ZERO,
        Vector3::new(0.365, 0.048, 0.365),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.captain_navy,
        Vector3::new(0.0, 0.018, 0.172),
        Vector3::new(0.08, 0.0, 0.0),
        Vector3::new(0.28, 0.024, 0.165),
        true,
    );
    // Gleaming brass locomotive badge on front & mini brass steam-whistle tucked on the right side!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.gold,
        Vector3::new(0.0, 0.095, 0.176),
        Vector3::ZERO,
        Vector3::new(0.11, 0.056, 0.024),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.brass_trim,
        Vector3::new(0.185, 0.068, 0.040),
        Vector3::new(FRAC_PI_2 - 0.15, 0.0, 0.0),
        Vector3::new(0.044, 0.155, 0.044),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.hoard_glow,
        Vector3::new(0.185, 0.080, 0.115),
        Vector3::ZERO,
        Vector3::splat(0.036),
        false,
    );
    root
}

/// Build the towering golden-striped `BeehiveWig` returning `(root, orbiting_bees_pivot)`.
pub(super) fn build_beehive_wig_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearBeehiveWig");

    // 5 stacked diminishing golden-amber ribbed beehive tiers rising into an unmistakable tower!
    const TIERS: [(f32, f32, usize); 5] = [
        (0.050, 0.40, 0),
        (0.125, 0.37, 1),
        (0.200, 0.32, 0),
        (0.270, 0.25, 2),
        (0.332, 0.17, 0),
    ];
    for (ty, diam, m_idx) in TIERS {
        let mat = match m_idx {
            0 => &mats.straw_hat,
            1 => &mats.hard_hat_yellow,
            _ => &mats.hay_gold,
        };
        add_part(
            &mut root,
            &mesh_cache.torus_12x6,
            mat,
            Vector3::new(0.0, ty, -0.012),
            Vector3::ZERO,
            Vector3::new(diam, 0.30, diam),
            true,
        );
    }
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.hard_hat_yellow,
        Vector3::new(0.0, 0.370, -0.012),
        Vector3::ZERO,
        Vector3::new(0.14, 0.11, 0.14),
        true,
    );
    // Dark oval beehive entrance hole + glossy dripping golden honey beads!
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.wood_dark,
        Vector3::new(0.0, 0.135, 0.155),
        Vector3::ZERO,
        Vector3::new(0.088, 0.105, 0.048),
        false,
    );
    for (hx, hy, hz) in [
        (-0.085_f32, 0.095_f32, 0.162_f32),
        (0.068, 0.188, 0.145),
        (0.142, 0.108, 0.055),
    ] {
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.glow_mushroom_amber,
            Vector3::new(hx, hy, hz),
            Vector3::ZERO,
            Vector3::new(0.042, 0.064, 0.042),
            false,
        );
    }
    // Animated orbiting mini cartoon bumblebees buzzing around the beehive!
    let mut bees = Node3D::new_alloc();
    bees.set_name("BeehiveOrbitingBeesPivot");
    bees.set_position(Vector3::new(0.0, 0.255, -0.012));
    for i in 0..3 {
        let ang = (i as f32 / 3.0) * TAU;
        let r = 0.265;
        let bx = ang.sin() * r;
        let bz = ang.cos() * r;
        let by = (i as f32 - 1.0) * 0.065;
        add_part(
            &mut bees,
            &mesh_cache.sphere_12x6,
            &mats.skate_yellow,
            Vector3::new(bx, by, bz),
            Vector3::ZERO,
            Vector3::new(0.052, 0.042, 0.064),
            false,
        );
        add_part(
            &mut bees,
            &mesh_cache.torus_12x6,
            &mats.eye_black,
            Vector3::new(bx, by, bz),
            Vector3::new(FRAC_PI_2, ang, 0.0),
            Vector3::new(0.056, 0.045, 0.056),
            false,
        );
        add_part(
            &mut bees,
            &mesh_cache.sphere_12x6,
            &mats.cup_white,
            Vector3::new(bx, by + 0.028, bz),
            Vector3::ZERO,
            Vector3::new(0.068, 0.014, 0.036),
            false,
        );
    }
    root.add_child(&bees);
    (root, bees)
}

/// Build the 4-antenna `WifiRouterCrown` returning `(root, signal_pulse_pivot)`.
pub(super) fn build_wifi_router_crown_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearWifiRouterCrown");

    // Matte-black dual-band router slab strapped flat atop the ferret's crown.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.068, 0.0),
        Vector3::ZERO,
        Vector3::new(0.36, 0.072, 0.25),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.collar_silver,
        Vector3::new(0.0, 0.108, 0.0),
        Vector3::ZERO,
        Vector3::new(0.28, 0.012, 0.18),
        false,
    );
    // 5 glowing front status LEDs (power, WAN, 2.4GHz, 5GHz, LAN).
    for (i, lx) in [-0.11_f32, -0.055, 0.0, 0.055, 0.11].iter().enumerate() {
        let led_mat = match i {
            0 | 1 => &mats.foliage_meadow,
            2 | 3 => &mats.crystal_cyan,
            _ => &mats.glow_mushroom_amber,
        };
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            led_mat,
            Vector3::new(*lx, 0.068, 0.128),
            Vector3::ZERO,
            Vector3::splat(0.022),
            false,
        );
    }
    // 4 unmistakable tall adjustable black Wi-Fi paddle antennas at the four corners!
    const ANTENNAS: [(f32, f32, f32, f32); 4] = [
        (-0.165, 0.095, 0.26, 0.22),
        (0.165, 0.095, 0.26, -0.22),
        (-0.165, -0.095, -0.26, 0.28),
        (0.165, -0.095, -0.26, -0.28),
    ];
    for (ax, az, pitch, roll) in ANTENNAS {
        add_part(
            &mut root,
            &mesh_cache.cyl_8,
            &mats.eye_black,
            Vector3::new(ax, 0.215, az),
            Vector3::new(pitch, 0.0, roll),
            Vector3::new(0.026, 0.29, 0.026),
            true,
        );
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.crystal_cyan,
            Vector3::new(ax - roll * 0.14, 0.352, az + pitch * 0.14),
            Vector3::ZERO,
            Vector3::splat(0.030),
            false,
        );
    }
    // Animated glowing cyan Wi-Fi signal arcs hovering above the router!
    let mut pulse = Node3D::new_alloc();
    pulse.set_name("WifiSignalPulsePivot");
    pulse.set_position(Vector3::new(0.0, 0.220, 0.0));
    add_part(
        &mut pulse,
        &mesh_cache.torus_12x6,
        &mats.crystal_cyan,
        Vector3::new(0.0, 0.03, 0.0),
        Vector3::ZERO,
        Vector3::new(0.16, 0.08, 0.16),
        false,
    );
    add_part(
        &mut pulse,
        &mesh_cache.torus_12x6,
        &mats.glow_mushroom_cyan,
        Vector3::new(0.0, 0.095, 0.0),
        Vector3::ZERO,
        Vector3::new(0.28, 0.08, 0.28),
        false,
    );
    root.add_child(&pulse);
    (root, pulse)
}

/// Build the hand-crumpled shiny metallic `TinfoilHat` with twisted spire & alien-dish loop.
pub(super) fn build_tinfoil_hat_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearTinfoilHat");

    // Crinkled uneven rolled metallic foil brim cuff.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.mirror_chrome,
        Vector3::new(0.0, 0.025, 0.0),
        Vector3::new(0.06, 0.0, -0.05),
        Vector3::new(0.42, 0.24, 0.40),
        true,
    );
    // Overlapping asymmetrical crumpled aluminum-foil cone facets!
    add_part(
        &mut root,
        &mesh_cache.cone_10,
        &mats.mirror_chrome,
        Vector3::new(0.0, 0.215, 0.0),
        Vector3::new(-0.08, 0.25, 0.07),
        Vector3::new(0.36, 0.39, 0.34),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cone_10,
        &mats.collar_silver,
        Vector3::new(0.035, 0.165, -0.025),
        Vector3::new(0.14, 0.80, -0.18),
        Vector3::new(0.30, 0.28, 0.28),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.mirror_chrome,
        Vector3::new(-0.095, 0.115, 0.065),
        Vector3::new(0.28, 0.55, 0.38),
        Vector3::new(0.11, 0.15, 0.08),
        false,
    );
    // Proud twisted aluminum spire tipped with glowing green/cyan "abduction hotline" coil!
    add_part(
        &mut root,
        &mesh_cache.cone_10,
        &mats.mirror_chrome,
        Vector3::new(0.015, 0.435, -0.015),
        Vector3::new(-0.18, 0.0, 0.16),
        Vector3::new(0.088, 0.19, 0.088),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.glow_mushroom_cyan,
        Vector3::new(0.028, 0.515, -0.032),
        Vector3::new(FRAC_PI_2, 0.35, 0.0),
        Vector3::new(0.10, 0.065, 0.10),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.crystal_cyan,
        Vector3::new(0.028, 0.515, -0.032),
        Vector3::ZERO,
        Vector3::splat(0.036),
        false,
    );
    root
}

/// Build the high-vis checkered `TrafficWardenCap` with peaked visor, silver star & mini stoplight.
pub(super) fn build_traffic_warden_cap_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearTrafficWardenCap");

    // Navy metropolitan officer crown + flared top plateau.
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.captain_navy,
        Vector3::new(0.0, 0.105, -0.008),
        Vector3::ZERO,
        Vector3::new(0.40, 0.125, 0.40),
        true,
    );
    // High-visibility yellow-and-white checkered enforcement band.
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.hard_hat_yellow,
        Vector3::new(0.0, 0.036, 0.0),
        Vector3::ZERO,
        Vector3::new(0.365, 0.052, 0.365),
        false,
    );
    for i in 0..8 {
        let ang = (i as f32 / 8.0) * TAU;
        let sq_mat = if i % 2 == 0 {
            &mats.cup_white
        } else {
            &mats.eye_black
        };
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            sq_mat,
            Vector3::new(ang.sin() * 0.184, 0.036, ang.cos() * 0.184),
            Vector3::new(0.0, ang, 0.0),
            Vector3::new(0.048, 0.032, 0.014),
            false,
        );
    }
    // Glossy patent-black peaked visor bill + gleaming silver-and-gold enforcement badge.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.eye_black,
        Vector3::new(0.0, 0.016, 0.175),
        Vector3::new(0.10, 0.0, 0.0),
        Vector3::new(0.28, 0.022, 0.17),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.mirror_chrome,
        Vector3::new(0.0, 0.112, 0.195),
        Vector3::ZERO,
        Vector3::new(0.090, 0.090, 0.030),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.gold,
        Vector3::new(0.0, 0.112, 0.208),
        Vector3::ZERO,
        Vector3::splat(0.044),
        false,
    );
    // Cute mini STOP/GO traffic-signal badge clipped onto the side band!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(-0.195, 0.095, 0.035),
        Vector3::ZERO,
        Vector3::new(0.032, 0.105, 0.048),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.cup_red,
        Vector3::new(-0.212, 0.122, 0.035),
        Vector3::ZERO,
        Vector3::splat(0.026),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.foliage_meadow,
        Vector3::new(-0.212, 0.068, 0.035),
        Vector3::ZERO,
        Vector3::splat(0.026),
        false,
    );
    root
}

// ---------------------------------------------------------------------------
// Face Slot Builders (10 — indices 60..70) — attached to `rig.face_socket`
// ---------------------------------------------------------------------------

/// Build the dual-color cyan/amber `QuantumSwapShades` with glowing center swap jewel.
pub(super) fn build_quantum_swap_shades_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearQuantumSwapShades");

    // Sleek chrome brow bar & temples.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.mirror_chrome,
        Vector3::new(0.0, 0.022, 0.018),
        Vector3::ZERO,
        Vector3::new(0.22, 0.020, 0.026),
        true,
    );
    for side in [-1.0_f32, 1.0_f32] {
        // Left (+X) cyan entangled lens, right (-X) amber entangled lens!
        let lens_mat = if side > 0.0 {
            &mats.crystal_cyan
        } else {
            &mats.glow_mushroom_amber
        };
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.steel_dark,
            Vector3::new(side * 0.058, 0.004, 0.016),
            Vector3::new(0.0, 0.0, side * 0.10),
            Vector3::new(0.098, 0.062, 0.024),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            lens_mat,
            Vector3::new(side * 0.058, 0.004, 0.026),
            Vector3::new(0.0, 0.0, side * 0.10),
            Vector3::new(0.082, 0.044, 0.014),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.collar_silver,
            Vector3::new(side * 0.106, 0.012, -0.052),
            Vector3::ZERO,
            Vector3::new(0.016, 0.020, 0.135),
            false,
        );
    }
    // Glowing golden quantum-swap diamond emblem on the nose bridge.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.hoard_glow,
        Vector3::new(0.0, 0.014, 0.032),
        Vector3::new(0.0, 0.0, FRAC_PI_4),
        Vector3::new(0.032, 0.032, 0.016),
        false,
    );
    root
}

/// Build the holographic cyan `PhaseShiftVisor` returning `(root, holo_scan_pivot)`.
pub(super) fn build_phase_shift_visor_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearPhaseShiftVisor");

    // Translucent wrap-around holographic shield pane.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.glass_dome,
        Vector3::new(0.0, 0.006, 0.026),
        Vector3::ZERO,
        Vector3::new(0.22, 0.092, 0.028),
        false,
    );
    // Glowing neon-cyan upper & lower holo emitter rails + dark steel side pods.
    for sy in [-0.040_f32, 0.052] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.crystal_cyan,
            Vector3::new(0.0, sy, 0.028),
            Vector3::ZERO,
            Vector3::new(0.228, 0.014, 0.032),
            false,
        );
    }
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.cyl_8,
            &mats.steel_dark,
            Vector3::new(side * 0.112, 0.006, -0.004),
            Vector3::new(0.0, 0.0, FRAC_PI_2),
            Vector3::new(0.068, 0.034, 0.068),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.steel_dark,
            Vector3::new(side * 0.106, 0.006, -0.060),
            Vector3::ZERO,
            Vector3::new(0.018, 0.026, 0.125),
            false,
        );
    }
    // Animated holographic cyan phase-scan line sliding cleanly across the visor!
    let mut scan = Node3D::new_alloc();
    scan.set_name("PhaseShiftScanPivot");
    scan.set_position(Vector3::new(0.0, 0.006, 0.042));
    add_part(
        &mut scan,
        &mesh_cache.box_unit,
        &mats.glow_mushroom_cyan,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(0.024, 0.078, 0.012),
        false,
    );
    root.add_child(&scan);
    (root, scan)
}

/// Build the juicy grin-shaped `WatermelonSmile` snout attachment studded with glossy black seeds.
pub(super) fn build_watermelon_smile_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearWatermelonSmile");

    // Dark-green outer crescent rind & pale-mint inner pith bar seated across the lower snout.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.foliage_pine,
        Vector3::new(0.0, -0.068, 0.048),
        Vector3::ZERO,
        Vector3::new(0.24, 0.030, 0.056),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.pastel_mint,
        Vector3::new(0.0, -0.048, 0.048),
        Vector3::ZERO,
        Vector3::new(0.228, 0.018, 0.052),
        false,
    );
    // Juicy crimson watermelon wedge body curving upward into a cheerful summer smile!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.apple_red,
        Vector3::new(0.0, -0.018, 0.048),
        Vector3::ZERO,
        Vector3::new(0.215, 0.054, 0.048),
        true,
    );
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.foliage_pine,
            Vector3::new(side * 0.125, -0.040, 0.032),
            Vector3::new(0.0, -side * 0.42, side * 0.58),
            Vector3::new(0.075, 0.026, 0.048),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.apple_red,
            Vector3::new(side * 0.105, -0.014, 0.036),
            Vector3::new(0.0, -side * 0.36, side * 0.42),
            Vector3::new(0.068, 0.044, 0.044),
            false,
        );
    }
    // 6 unmistakable glossy black watermelon seeds poking out the front!
    for (sx, sy) in [
        (-0.072_f32, -0.022_f32),
        (-0.038, -0.008),
        (0.0, -0.024),
        (0.038, -0.008),
        (0.072, -0.022),
        (0.0, 0.002),
    ] {
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.eye_black,
            Vector3::new(sx, sy, 0.074),
            Vector3::ZERO,
            Vector3::new(0.016, 0.024, 0.012),
            false,
        );
    }
    root
}

/// Build the festive domino-mask `PartyKazooMask` returning `(root, kazoo_roll_pivot)`.
pub(super) fn build_party_kazoo_mask_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearPartyKazooMask");

    // Bright pink carnival domino eye-mask with golden brow flourishes & blue side straps.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.shopper_pink,
        Vector3::new(0.0, 0.012, 0.018),
        Vector3::ZERO,
        Vector3::new(0.215, 0.062, 0.022),
        true,
    );
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.torus_12x6,
            &mats.gold,
            Vector3::new(side * 0.058, 0.010, 0.026),
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::new(0.088, 0.056, 0.088),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.trampoline_blue,
            Vector3::new(side * 0.105, 0.010, -0.052),
            Vector3::ZERO,
            Vector3::new(0.014, 0.020, 0.135),
            false,
        );
    }
    // White plastic kazoo mouthpiece extending straight forward from the snout.
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.cup_white,
        Vector3::new(0.0, -0.048, 0.068),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.034, 0.085, 0.034),
        false,
    );
    // Animated coiled polka-dot carnival paper horn roll jutting forward!
    let mut roll = Node3D::new_alloc();
    roll.set_name("PartyKazooRollPivot");
    roll.set_position(Vector3::new(0.0, -0.048, 0.115));
    add_part(
        &mut roll,
        &mesh_cache.box_unit,
        &mats.carnival_stripe,
        Vector3::new(0.0, 0.0, 0.055),
        Vector3::ZERO,
        Vector3::new(0.048, 0.018, 0.115),
        true,
    );
    add_part(
        &mut roll,
        &mesh_cache.cyl_12,
        &mats.carnival_stripe,
        Vector3::new(0.0, 0.018, 0.115),
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(0.072, 0.054, 0.072),
        true,
    );
    add_part(
        &mut roll,
        &mesh_cache.sphere_12x6,
        &mats.skate_yellow,
        Vector3::new(0.0, 0.024, 0.158),
        Vector3::ZERO,
        Vector3::new(0.055, 0.038, 0.038),
        false,
    );
    root.add_child(&roll);
    (root, roll)
}

/// Build the green tree-frog `FrogTongueSnout` returning `(root, tongue_curl_pivot)`.
pub(super) fn build_frog_tongue_snout_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearFrogTongueSnout");

    // Meadow-green frog snout band & wide smiling frog cheeks.
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.foliage_meadow,
        Vector3::new(0.0, -0.025, 0.032),
        Vector3::ZERO,
        Vector3::new(0.22, 0.092, 0.115),
        true,
    );
    // Twin adorable bulbous cartoon frog eyes perched atop the brow!
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.foliage_meadow,
            Vector3::new(side * 0.072, 0.068, 0.024),
            Vector3::ZERO,
            Vector3::splat(0.082),
            true,
        );
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.skate_yellow,
            Vector3::new(side * 0.072, 0.070, 0.054),
            Vector3::ZERO,
            Vector3::new(0.054, 0.054, 0.032),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.eye_black,
            Vector3::new(side * 0.072, 0.070, 0.068),
            Vector3::ZERO,
            Vector3::new(0.036, 0.014, 0.012),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.foliage_apple,
            Vector3::new(side * 0.104, -0.010, -0.045),
            Vector3::ZERO,
            Vector3::new(0.016, 0.022, 0.13),
            false,
        );
    }
    // Animated curled sticky pink frog tongue jutting playfully out of the snout!
    let mut tongue = Node3D::new_alloc();
    tongue.set_name("FrogTongueCurlPivot");
    tongue.set_position(Vector3::new(0.0, -0.042, 0.088));
    add_part(
        &mut tongue,
        &mesh_cache.cyl_8,
        &mats.shopper_pink,
        Vector3::new(0.0, 0.0, 0.042),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.034, 0.088, 0.022),
        false,
    );
    add_part(
        &mut tongue,
        &mesh_cache.torus_12x6,
        &mats.pink_nose,
        Vector3::new(0.0, -0.014, 0.095),
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(0.074, 0.068, 0.074),
        false,
    );
    root.add_child(&tongue);
    (root, tongue)
}

/// Build the curly handlebar `SpaghettiMustache` garnished with marinara, mini meatballs & basil.
pub(super) fn build_spaghetti_mustache_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearSpaghettiMustache");

    // Plump golden-yellow coiled spaghetti-noodle handlebar mustache sweeping both ways!
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.skate_yellow,
        Vector3::new(0.0, -0.044, 0.068),
        Vector3::ZERO,
        Vector3::new(0.082, 0.048, 0.048),
        true,
    );
    for side in [-1.0_f32, 1.0_f32] {
        // Thick noodle bundle sweeping outward + curled handlebar tip.
        add_part(
            &mut root,
            &mesh_cache.cyl_12,
            &mats.skate_yellow,
            Vector3::new(side * 0.068, -0.050, 0.064),
            Vector3::new(0.0, -side * 0.22, FRAC_PI_2 + side * 0.18),
            Vector3::new(0.046, 0.115, 0.042),
            true,
        );
        add_part(
            &mut root,
            &mesh_cache.cyl_8,
            &mats.hay_gold,
            Vector3::new(side * 0.066, -0.036, 0.072),
            Vector3::new(0.0, -side * 0.22, FRAC_PI_2 + side * 0.10),
            Vector3::new(0.026, 0.110, 0.026),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.torus_12x6,
            &mats.skate_yellow,
            Vector3::new(side * 0.135, -0.028, 0.052),
            Vector3::new(FRAC_PI_2, -side * 0.25, 0.0),
            Vector3::new(0.074, 0.062, 0.074),
            false,
        );
        // Chunky mini marinara meatball tucked inside each mustache curl + basil leaf!
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.fur_brown,
            Vector3::new(side * 0.110, -0.056, 0.074),
            Vector3::ZERO,
            Vector3::splat(0.044),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.apple_red,
            Vector3::new(side * 0.048, -0.036, 0.086),
            Vector3::ZERO,
            Vector3::splat(0.026),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.foliage_meadow,
            Vector3::new(side * 0.082, -0.032, 0.084),
            Vector3::new(0.0, 0.0, side * 0.45),
            Vector3::new(0.026, 0.016, 0.010),
            false,
        );
    }
    root
}

/// Build the charming budget Halloween `BedsheetGhostMask` with cut-out oval eyes & spooky mouth.
pub(super) fn build_bedsheet_ghost_mask_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearBedsheetGhostMask");

    // Soft draped white bedsheet hood framing the face & snout with wavy ghost-hem folds.
    add_part(
        &mut root,
        &mesh_cache.sphere_16x8,
        &mats.porcelain_white,
        Vector3::new(0.0, 0.008, -0.004),
        Vector3::ZERO,
        Vector3::new(0.28, 0.24, 0.22),
        true,
    );
    // Scalloped hanging ghost-sheet curtain lobes draping down the cheeks & chin.
    for i in 0..5 {
        let frac = i as f32 - 2.0;
        let x = frac * 0.056;
        let z = 0.068 - frac.abs() * 0.036;
        add_part(
            &mut root,
            &mesh_cache.cyl_12,
            &mats.cup_white,
            Vector3::new(x, -0.072, z),
            Vector3::ZERO,
            Vector3::new(0.068, 0.13, 0.058),
            true,
        );
    }
    // Two comically snipped dark oval eyeholes with tiny eerie cyan gleam specks!
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.eye_black,
            Vector3::new(side * 0.054, 0.022, 0.100),
            Vector3::ZERO,
            Vector3::new(0.048, 0.064, 0.018),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.crystal_cyan,
            Vector3::new(side * 0.054, 0.026, 0.109),
            Vector3::ZERO,
            Vector3::splat(0.014),
            false,
        );
    }
    // Surprised spooky "WOOOO!" oval cut-out mouth!
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.eye_black,
        Vector3::new(0.0, -0.052, 0.098),
        Vector3::ZERO,
        Vector3::new(0.044, 0.058, 0.018),
        false,
    );
    root
}

/// Build the cozy quilted lavender `SnoozeSleepMask` with golden closed lashes & mini alarm bells.
pub(super) fn build_snooze_sleep_mask_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearSnoozeSleepMask");

    // Plush puffed pastel-purple quilted sleep-mask pillow across both eyes.
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.musician_purple,
            Vector3::new(side * 0.056, 0.008, 0.020),
            Vector3::ZERO,
            Vector3::new(0.118, 0.088, 0.044),
            true,
        );
        // Cute curved golden closed-eyelash arcs printed on each eye pillow!
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.gold,
            Vector3::new(side * 0.056, 0.004, 0.042),
            Vector3::new(0.0, 0.0, -side * 0.12),
            Vector3::new(0.052, 0.010, 0.008),
            false,
        );
        // Cozy elastic lavender head straps.
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.pastel_blue,
            Vector3::new(side * 0.106, 0.010, -0.052),
            Vector3::ZERO,
            Vector3::new(0.016, 0.024, 0.14),
            false,
        );
        // Twin tiny brass alarm-clock bells perched right atop the sleep mask brow!
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.gold,
            Vector3::new(side * 0.056, 0.068, 0.024),
            Vector3::ZERO,
            Vector3::new(0.044, 0.036, 0.036),
            false,
        );
    }
    // Bridge cushion & tiny brass alarm clapper hammer between the twin bells.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.musician_purple,
        Vector3::new(0.0, 0.016, 0.020),
        Vector3::ZERO,
        Vector3::new(0.058, 0.044, 0.032),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.hoard_glow,
        Vector3::new(0.0, 0.072, 0.024),
        Vector3::ZERO,
        Vector3::new(0.014, 0.038, 0.014),
        false,
    );
    root
}

/// Build the luminous LED halo `RingLightShades` with twin glowing rings & center selfie phone clip.
pub(super) fn build_ring_light_shades_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearRingLightShades");

    // Sleek dark bridge & rose-gold temples.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.012, 0.022),
        Vector3::ZERO,
        Vector3::new(0.064, 0.018, 0.020),
        false,
    );
    for side in [-1.0_f32, 1.0_f32] {
        // Dark backing ring + dazzling glowing LED ring-light halo around each lens!
        add_part(
            &mut root,
            &mesh_cache.torus_12x6,
            &mats.steel_dark,
            Vector3::new(side * 0.062, 0.010, 0.018),
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::new(0.125, 0.085, 0.125),
            true,
        );
        add_part(
            &mut root,
            &mesh_cache.torus_12x6,
            &mats.lamp_glow,
            Vector3::new(side * 0.062, 0.010, 0.028),
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::new(0.118, 0.068, 0.118),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.cyl_12,
            &mats.glass_cyan,
            Vector3::new(side * 0.062, 0.010, 0.024),
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::new(0.086, 0.010, 0.086),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.shopper_pink,
            Vector3::new(side * 0.112, 0.012, -0.052),
            Vector3::ZERO,
            Vector3::new(0.014, 0.018, 0.135),
            false,
        );
    }
    // Tiny mini-smartphone clip perched right above the bridge!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.064, 0.026),
        Vector3::ZERO,
        Vector3::new(0.042, 0.068, 0.016),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.crystal_cyan,
        Vector3::new(0.0, 0.064, 0.034),
        Vector3::ZERO,
        Vector3::new(0.032, 0.052, 0.008),
        false,
    );
    root
}

/// Build the stern half-moon `HoaReadingGlasses` with gold bridge & beaded eyeglass chain.
pub(super) fn build_hoa_reading_glasses_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearHoaReadingGlasses");

    // Low-perched gold nose bridge so the ferret peers sternly over the top rims!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.gold,
        Vector3::new(0.0, -0.006, 0.028),
        Vector3::ZERO,
        Vector3::new(0.044, 0.012, 0.014),
        false,
    );
    for side in [-1.0_f32, 1.0_f32] {
        // Stern rectangular tortoiseshell half-rim frames & clear lenses.
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.wood_dark,
            Vector3::new(side * 0.058, -0.008, 0.028),
            Vector3::ZERO,
            Vector3::new(0.094, 0.044, 0.018),
            true,
        );
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.space_glass,
            Vector3::new(side * 0.058, -0.008, 0.032),
            Vector3::ZERO,
            Vector3::new(0.078, 0.030, 0.012),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.wood_dark,
            Vector3::new(side * 0.104, -0.004, -0.045),
            Vector3::ZERO,
            Vector3::new(0.012, 0.016, 0.14),
            false,
        );
        // Classic HOA beaded pearl-and-gold reading-glasses chain draping along each cheek!
        for b in 0..4 {
            let t = b as f32;
            let bead_mat = if b % 2 == 0 {
                &mats.cup_white
            } else {
                &mats.gold
            };
            add_part(
                &mut root,
                &mesh_cache.sphere_12x6,
                bead_mat,
                Vector3::new(side * 0.110, -0.020 - t * 0.024, 0.016 - t * 0.018),
                Vector3::ZERO,
                Vector3::splat(0.018),
                false,
            );
        }
    }
    root
}

// ---------------------------------------------------------------------------
// Back Slot Builders (First 5 — indices 70..75) — attached to `rig.back_socket`
// ---------------------------------------------------------------------------

/// Build the VHS chronal `RecallLoopThruster` returning `(root, rewind_spool_pivot)`.
pub(super) fn build_recall_loop_thruster_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearRecallLoopThruster");

    // Retro-futuristic dark-steel cassette thruster chassis with silver trim.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.06, -0.04),
        Vector3::ZERO,
        Vector3::new(0.32, 0.30, 0.16),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.collar_silver,
        Vector3::new(0.0, 0.195, -0.04),
        Vector3::ZERO,
        Vector3::new(0.34, 0.036, 0.18),
        false,
    );
    // Twin angled bottom temporal jet thrusters glowing cyan!
    for side in [-0.105_f32, 0.105] {
        add_part(
            &mut root,
            &mesh_cache.cone_10,
            &mats.trampoline_blue,
            Vector3::new(side, -0.125, -0.04),
            Vector3::ZERO,
            Vector3::new(0.095, 0.12, 0.095),
            true,
        );
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.crystal_cyan,
            Vector3::new(side, -0.185, -0.04),
            Vector3::ZERO,
            Vector3::new(0.068, 0.048, 0.068),
            false,
        );
    }
    // Animated VHS time-rewind reel spinning cleanly on the back face (-Z)!
    let mut spool = Node3D::new_alloc();
    spool.set_name("RecallRewindSpoolPivot");
    spool.set_position(Vector3::new(0.0, 0.06, -0.128));
    add_part(
        &mut spool,
        &mesh_cache.torus_12x6,
        &mats.crystal_cyan,
        Vector3::ZERO,
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.22, 0.11, 0.22),
        false,
    );
    for i in 0..3 {
        let ang = (i as f32 / 3.0) * TAU;
        add_part(
            &mut spool,
            &mesh_cache.box_unit,
            &mats.hoard_glow,
            Vector3::ZERO,
            Vector3::new(0.0, 0.0, ang),
            Vector3::new(0.17, 0.024, 0.018),
            false,
        );
    }
    add_part(
        &mut spool,
        &mesh_cache.sphere_12x6,
        &mats.collar_silver,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::splat(0.056),
        false,
    );
    root.add_child(&spool);
    (root, spool)
}

/// Build the bungee-slingshot `ElasticNoodleRig` with coiled elastic cords & side chrome hooks.
pub(super) fn build_elastic_noodle_rig_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearElasticNoodleRig");

    // High-vis tangerine-orange & steel slingshot anchor frame.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.05, 0.03),
        Vector3::ZERO,
        Vector3::new(0.30, 0.28, 0.08),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.chicken_beak,
        Vector3::new(0.0, 0.05, -0.04),
        Vector3::ZERO,
        Vector3::new(0.26, 0.22, 0.10),
        true,
    );
    // Chunky stacked springy orange & neon-pink elastic bungee cord coils!
    for (i, cy) in [-0.045_f32, 0.020, 0.085, 0.150].iter().enumerate() {
        let coil_mat = if i % 2 == 0 {
            &mats.chicken_beak
        } else {
            &mats.shopper_pink
        };
        add_part(
            &mut root,
            &mesh_cache.torus_12x6,
            coil_mat,
            Vector3::new(0.0, *cy, -0.105),
            Vector3::ZERO,
            Vector3::new(0.26, 0.18, 0.14),
            true,
        );
    }
    // Twin side chrome anchor-grapple winches & yellow sling Y-arms!
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.cyl_12,
            &mats.skate_yellow,
            Vector3::new(side * 0.17, 0.10, -0.05),
            Vector3::new(0.0, 0.0, -side * 0.35),
            Vector3::new(0.058, 0.22, 0.058),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.torus_12x6,
            &mats.mirror_chrome,
            Vector3::new(side * 0.21, 0.21, -0.05),
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::new(0.095, 0.065, 0.095),
            false,
        );
    }
    root
}

/// Build the `JumpPadDispenser` rack visibly carrying a bright blue-and-gold mini stunt bounce pad.
pub(super) fn build_jump_pad_dispenser_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearJumpPadDispenser");

    // Dark-steel dispenser rack harness mounted against the back.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.05, 0.03),
        Vector3::ZERO,
        Vector3::new(0.32, 0.30, 0.08),
        true,
    );
    // Miniature bright blue-and-gold bounce pad slotted on the dispenser face (-Z)!
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.trampoline_blue,
        Vector3::new(0.0, 0.06, -0.075),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.36, 0.085, 0.36),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.gold,
        Vector3::new(0.0, 0.06, -0.088),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.38, 0.14, 0.38),
        false,
    );
    // Glowing upward launch chevron arrows on the pad face.
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.hoard_glow,
            Vector3::new(side * 0.044, 0.078, -0.122),
            Vector3::new(0.0, 0.0, side * 0.72),
            Vector3::new(0.032, 0.12, 0.016),
            false,
        );
    }
    // Neon green/cyan ready-charge pips on top rack corners.
    for side in [-0.13_f32, 0.13] {
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.glow_mushroom_cyan,
            Vector3::new(side, 0.21, -0.01),
            Vector3::ZERO,
            Vector3::splat(0.042),
            false,
        );
    }
    root
}

/// Build the black-hole `PocketVoidPack` returning `(root, void_ring_pivot)`.
pub(super) fn build_pocket_void_pack_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearPocketVoidPack");

    // Containment harness plate & 4 magnetic stabilizer claw arms.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.05, 0.04),
        Vector3::ZERO,
        Vector3::new(0.28, 0.28, 0.08),
        true,
    );
    for i in 0..4 {
        let ang = (i as f32 / 4.0) * TAU + FRAC_PI_4;
        let cx = ang.cos() * 0.14;
        let cy = 0.06 + ang.sin() * 0.14;
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.collar_silver,
            Vector3::new(cx, cy, -0.04),
            Vector3::new(0.0, 0.0, ang),
            Vector3::new(0.085, 0.032, 0.14),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.crystal_amethyst,
            Vector3::new(cx * 1.12, 0.06 + ang.sin() * 0.155, -0.11),
            Vector3::ZERO,
            Vector3::splat(0.036),
            false,
        );
    }
    // Ink-black singularity sphere in the center.
    add_part(
        &mut root,
        &mesh_cache.sphere_16x8,
        &mats.eye_black,
        Vector3::new(0.0, 0.06, -0.095),
        Vector3::ZERO,
        Vector3::splat(0.20),
        true,
    );
    // Animated spinning amethyst-purple & golden accretion rings around the pocket black hole!
    let mut ring = Node3D::new_alloc();
    ring.set_name("PocketVoidAccretionPivot");
    ring.set_position(Vector3::new(0.0, 0.06, -0.095));
    add_part(
        &mut ring,
        &mesh_cache.torus_12x6,
        &mats.crystal_amethyst,
        Vector3::ZERO,
        Vector3::new(FRAC_PI_2 + 0.35, 0.25, 0.0),
        Vector3::new(0.36, 0.12, 0.36),
        false,
    );
    add_part(
        &mut ring,
        &mesh_cache.torus_12x6,
        &mats.hoard_glow,
        Vector3::ZERO,
        Vector3::new(FRAC_PI_2 - 0.35, -0.25, 0.0),
        Vector3::new(0.29, 0.08, 0.29),
        false,
    );
    root.add_child(&ring);
    (root, ring)
}

/// Build the red-white striped carnival `PopcornKettlePack` returning `(root, popcorn_lid_pivot)`.
pub(super) fn build_popcorn_kettle_pack_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearPopcornKettlePack");

    // Red-and-white striped carnival popcorn kettle housing with gold rails & red base plinth.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.carnival_stripe,
        Vector3::new(0.0, 0.05, -0.05),
        Vector3::ZERO,
        Vector3::new(0.29, 0.34, 0.22),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.cup_red,
        Vector3::new(0.0, -0.105, -0.05),
        Vector3::ZERO,
        Vector3::new(0.31, 0.055, 0.24),
        true,
    );
    // Gold vertical corner frame posts & side brass kettle-crank handle.
    for sx in [-0.148_f32, 0.148] {
        for sz in [-0.160_f32, 0.060] {
            add_part(
                &mut root,
                &mesh_cache.cyl_8,
                &mats.gold,
                Vector3::new(sx, 0.055, sz),
                Vector3::ZERO,
                Vector3::new(0.024, 0.35, 0.024),
                false,
            );
        }
    }
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.brass_trim,
        Vector3::new(0.185, 0.08, -0.05),
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(0.026, 0.08, 0.026),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.cup_red,
        Vector3::new(0.225, 0.08, -0.05),
        Vector3::ZERO,
        Vector3::splat(0.044),
        false,
    );
    // Animated rattling chrome kettle lid overflowing with fluffy buttered popcorn puffs!
    let mut lid = Node3D::new_alloc();
    lid.set_name("PopcornKettleLidPivot");
    lid.set_position(Vector3::new(0.0, 0.235, -0.05));
    add_part(
        &mut lid,
        &mesh_cache.cyl_12,
        &mats.mirror_chrome,
        Vector3::new(0.0, 0.065, 0.0),
        Vector3::new(0.0, 0.0, 0.14),
        Vector3::new(0.30, 0.028, 0.24),
        true,
    );
    add_part(
        &mut lid,
        &mesh_cache.sphere_12x6,
        &mats.gold,
        Vector3::new(-0.014, 0.095, 0.0),
        Vector3::ZERO,
        Vector3::splat(0.044),
        false,
    );
    const PUFFS: [([f32; 3], f32, usize); 6] = [
        ([-0.08, 0.022, -0.04], 0.088, 0),
        ([0.07, 0.028, -0.05], 0.092, 1),
        ([0.0, 0.036, 0.03], 0.086, 2),
        ([-0.06, 0.016, 0.06], 0.076, 1),
        ([0.09, 0.018, 0.04], 0.080, 0),
        ([0.0, 0.020, -0.08], 0.084, 2),
    ];
    for (p, s, m_idx) in PUFFS {
        let mat = match m_idx {
            0 => &mats.cup_white,
            1 => &mats.pastel_yellow,
            _ => &mats.skate_yellow,
        };
        add_part(
            &mut lid,
            &mesh_cache.sphere_12x6,
            mat,
            Vector3::new(p[0], p[1], p[2]),
            Vector3::ZERO,
            Vector3::splat(s),
            false,
        );
    }
    root.add_child(&lid);
    (root, lid)
}
