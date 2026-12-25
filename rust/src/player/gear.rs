//! Wearable ferret gear definitions, stat modifiers, and shared low-poly attachment builders.
//!
//! All geometry and materials are sourced from `MeshCache` and `MaterialPalette` (zero inline
//! `StandardMaterial3D` or procedural `*Mesh` allocations).

use crate::world::materials::MaterialPalette;
use crate::world::mesh_cache::MeshCache;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::{ArrayMesh, MeshInstance3D, Node3D, StandardMaterial3D};
use godot::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum GearKind {
    RedSoloCup = 0,
    YellowRollerSkates = 1,
    GoldenLadle = 2,
    HardHat = 3,
    SpaceHelmet = 4,
    SodaJetpack = 5,
    CaptainHat = 6,
}

impl GearKind {
    pub const COUNT: usize = 7;

    pub const ALL: [GearKind; 7] = [
        Self::RedSoloCup,
        Self::YellowRollerSkates,
        Self::GoldenLadle,
        Self::HardHat,
        Self::SpaceHelmet,
        Self::SodaJetpack,
        Self::CaptainHat,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::RedSoloCup => "Red Solo Cup",
            Self::YellowRollerSkates => "Roller Skates",
            Self::GoldenLadle => "Golden Ladle",
            Self::HardHat => "Hard Hat",
            Self::SpaceHelmet => "Space Helmet",
            Self::SodaJetpack => "Soda Jetpack",
            Self::CaptainHat => "Captain Hat",
        }
    }

    pub fn short_key_label(self) -> &'static str {
        match self {
            Self::RedSoloCup => "1:Cup",
            Self::YellowRollerSkates => "2:Skates",
            Self::GoldenLadle => "3:Ladle",
            Self::HardHat => "4:HardHat",
            Self::SpaceHelmet => "5:Space",
            Self::SodaJetpack => "6:Jetpack",
            Self::CaptainHat => "7:Captain",
        }
    }

    pub fn slot(self) -> GearSlot {
        match self {
            Self::RedSoloCup | Self::HardHat | Self::SpaceHelmet | Self::CaptainHat => GearSlot::Head,
            Self::YellowRollerSkates => GearSlot::Paws,
            Self::GoldenLadle => GearSlot::Hand,
            Self::SodaJetpack => GearSlot::Back,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GearSlot {
    Head,
    Paws,
    Hand,
    Back,
}

#[derive(Debug, Clone)]
pub struct GearLoadout {
    pub unlocked: [bool; GearKind::COUNT],
    pub equipped: [bool; GearKind::COUNT],
}

impl Default for GearLoadout {
    fn default() -> Self {
        Self::new()
    }
}

impl GearLoadout {
    pub fn new() -> Self {
        // Start with the 3 iconic concept-art items unlocked & equipped in sandbox spirit.
        let unlocked = [true; GearKind::COUNT];
        let mut equipped = [false; GearKind::COUNT];
        equipped[GearKind::RedSoloCup as usize] = true;
        equipped[GearKind::YellowRollerSkates as usize] = true;
        equipped[GearKind::GoldenLadle as usize] = true;
        Self { unlocked, equipped }
    }

    pub fn is_equipped(&self, kind: GearKind) -> bool {
        self.equipped[kind as usize]
    }

    pub fn toggle(&mut self, kind: GearKind) -> bool {
        if !self.unlocked[kind as usize] {
            return false;
        }
        let target = !self.equipped[kind as usize];
        // Exclusive per slot (Head hats swap cleanly; Skates/Ladle/Jetpack stack).
        if target && kind.slot() == GearSlot::Head {
            for k in GearKind::ALL {
                if k.slot() == GearSlot::Head {
                    self.equipped[k as usize] = false;
                }
            }
        }
        self.equipped[kind as usize] = target;
        true
    }

    pub fn speed_mult(&self) -> f32 {
        if self.is_equipped(GearKind::YellowRollerSkates) {
            1.65
        } else {
            1.0
        }
    }

    pub fn gravity_mult(&self) -> f32 {
        if self.is_equipped(GearKind::SpaceHelmet) {
            0.46
        } else {
            1.0
        }
    }

    pub fn attack_impulse_mult(&self) -> f32 {
        let mut m = 1.0;
        if self.is_equipped(GearKind::GoldenLadle) {
            m *= 1.55;
        }
        if self.is_equipped(GearKind::HardHat) {
            m *= 1.85
        }
        m
    }

    pub fn swim_mult(&self) -> f32 {
        if self.is_equipped(GearKind::CaptainHat) {
            1.8
        } else {
            1.0
        }
    }
}

fn add_part(
    parent: &mut Gd<Node3D>,
    mesh: &Gd<ArrayMesh>,
    mat: &Gd<StandardMaterial3D>,
    pos: Vector3,
    rot: Vector3,
    scale: Vector3,
    cast_shadow: bool,
) {
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_mesh(mesh);
    mi.set_material_override(mat);
    mi.set_position(pos);
    mi.set_rotation(rot);
    mi.set_scale(scale);
    if !cast_shadow {
        mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    }
    parent.add_child(&mi);
}

/// Build an inverted Red Solo Cup hat node using shared low-poly meshes and `MaterialPalette`.
pub fn build_red_solo_cup_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    build_red_solo_cup_from_parts(
        &mats.cup_red,
        &mats.cup_white,
        &mesh_cache.cyl_12,
        &mesh_cache.torus_12x6,
    )
}

/// Internal zero-allocation helper reused by `FerretAgent` ragdolls without holding full palette refs.
pub(crate) fn build_red_solo_cup_from_parts(
    cup_mat: &Gd<StandardMaterial3D>,
    white_mat: &Gd<StandardMaterial3D>,
    cyl_mesh: &Gd<ArrayMesh>,
    torus_mesh: &Gd<ArrayMesh>,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearRedSoloCup");

    add_part(
        &mut root,
        cyl_mesh,
        cup_mat,
        Vector3::new(0.0, 0.14, 0.0),
        Vector3::ZERO,
        Vector3::new(0.28, 0.28, 0.28),
        true,
    );
    // White rim ring at bottom of cup (tiny detail, shadows disabled).
    add_part(
        &mut root,
        torus_mesh,
        white_mat,
        Vector3::new(0.0, 0.015, 0.0),
        Vector3::ZERO,
        Vector3::new(0.34, 0.18, 0.34),
        false,
    );

    root.set_rotation(Vector3::new(-0.18, 0.0, 0.16));
    root
}

/// Build the Golden Ladle melee attachment using shared meshes and `MaterialPalette`.
pub fn build_golden_ladle_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearGoldenLadle");

    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.gold,
        Vector3::new(0.0, -0.08, 0.42),
        Vector3::new(std::f32::consts::FRAC_PI_2 - 0.35, 0.0, 0.0),
        Vector3::new(0.04, 0.92, 0.04),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.gold,
        Vector3::new(0.0, -0.24, 0.88),
        Vector3::ZERO,
        Vector3::new(0.32, 0.18, 0.32),
        true,
    );

    root
}

/// Build a single paw Roller Skate attachment (shadows disabled on tiny wheels).
pub fn build_roller_skate_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearRollerSkate");

    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.skate_yellow,
        Vector3::new(0.0, 0.06, 0.02),
        Vector3::ZERO,
        Vector3::new(0.11, 0.12, 0.18),
        true,
    );

    for (wx, wz) in [(-0.055, -0.05), (0.055, -0.05), (-0.055, 0.08), (0.055, 0.08)] {
        add_part(
            &mut root,
            &mesh_cache.cyl_8,
            &mats.skate_wheel,
            Vector3::new(wx, 0.03, wz),
            Vector3::new(0.0, 0.0, std::f32::consts::FRAC_PI_2),
            Vector3::new(0.072, 0.03, 0.072),
            false,
        );
    }

    root
}

/// Build the yellow Hard Hat head attachment using shared meshes and `MaterialPalette`.
pub fn build_hard_hat_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearHardHat");

    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.hard_hat_yellow,
        Vector3::new(0.0, 0.08, 0.0),
        Vector3::ZERO,
        Vector3::new(0.34, 0.22, 0.34),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.hard_hat_yellow,
        Vector3::new(0.0, 0.01, 0.02),
        Vector3::ZERO,
        Vector3::new(0.44, 0.025, 0.44),
        true,
    );
    root
}

/// Build the transparent Space Helmet attachment (glass dome does not cast shadows).
pub fn build_space_helmet_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearSpaceHelmet");

    add_part(
        &mut root,
        &mesh_cache.sphere_16x8,
        &mats.space_glass,
        Vector3::new(0.0, -0.02, 0.02),
        Vector3::ZERO,
        Vector3::new(0.50, 0.50, 0.50),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.collar_silver,
        Vector3::new(0.0, -0.18, 0.0),
        Vector3::ZERO,
        Vector3::new(0.42, 0.30, 0.42),
        false,
    );
    root
}

/// Build the twin-bottle Soda Jetpack back attachment using shared meshes and `MaterialPalette`.
pub fn build_soda_jetpack_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearSodaJetpack");

    for side in [-0.11_f32, 0.11_f32] {
        add_part(
            &mut root,
            &mesh_cache.cyl_12,
            &mats.jetpack_red,
            Vector3::new(side, 0.05, 0.0),
            Vector3::ZERO,
            Vector3::new(0.16, 0.36, 0.16),
            true,
        );
        add_part(
            &mut root,
            &mesh_cache.cyl_8,
            &mats.collar_silver,
            Vector3::new(side, -0.16, 0.0),
            Vector3::ZERO,
            Vector3::new(0.12, 0.09, 0.12),
            false,
        );
    }
    root
}

/// Build the Captain Hat head attachment (shadows disabled on tiny badge).
pub fn build_captain_hat_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearCaptainHat");

    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.cup_white,
        Vector3::new(0.0, 0.08, 0.0),
        Vector3::ZERO,
        Vector3::new(0.38, 0.12, 0.38),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.captain_navy,
        Vector3::new(0.0, 0.02, 0.14),
        Vector3::ZERO,
        Vector3::new(0.26, 0.025, 0.18),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.gold,
        Vector3::new(0.0, 0.09, 0.18),
        Vector3::ZERO,
        Vector3::new(0.07, 0.07, 0.07),
        false,
    );
    root
}
