//! Shared low-poly primitive meshes, single-surface vertex-colored biome meshes,
//! and cached `(Mesh, Shape3D)` templates for props, NPCs, and ragdoll rigs.
//!
//! Pure-Rust geometry builders live alongside `mesh_batch::MeshBuffer` so triangle
//! budgets, winding, and vertex-color wind masks are verified under `cargo test`.

use crate::world::builders::{NpcRole, PropKind};
use crate::world::mesh_batch::MeshBuffer;
use godot::builtin::Vector3;
use godot::classes::{ArrayMesh, BoxShape3D, CylinderShape3D, Mesh, Shape3D, SphereShape3D};
use godot::prelude::*;
use std::collections::HashMap;

/// Shared zero-duplicate mesh and physics-shape cache created once at startup.
pub struct MeshCache {
    pub box_unit: Gd<ArrayMesh>,
    pub cyl_8: Gd<ArrayMesh>,
    pub cyl_12: Gd<ArrayMesh>,
    pub cone_10: Gd<ArrayMesh>,
    pub sphere_12x6: Gd<ArrayMesh>,
    pub sphere_16x8: Gd<ArrayMesh>,
    pub torus_12x6: Gd<ArrayMesh>,
    pub particle_8x4: Gd<ArrayMesh>,
    /// Single-surface vertex-colored 3-tier pine (`~120 tris`, `COLOR.a` height mask for wind).
    pub tree_pine: Gd<ArrayMesh>,
    /// Single-surface vertex-colored multi-lobe oak/apple tree (`~140 tris`, `COLOR.a` wind mask).
    pub tree_oak: Gd<ArrayMesh>,
    /// Single-surface vertex-colored gabled suburban house + overhanging roof (1 draw call).
    pub sub_house: Gd<ArrayMesh>,
    prop_templates: HashMap<PropKind, (Gd<Mesh>, Gd<Shape3D>)>,
    npc_templates: HashMap<NpcRole, (Gd<Mesh>, Gd<Shape3D>)>,
    ragdoll_shapes: [Gd<Shape3D>; 4],
}

/// Pure-Rust builder for the 3-tier vertex-colored pine tree (`~120 tris`, base at `y = 0`).
/// `COLOR.a` encodes the wind sway mask (`0.0` trunk, rising smoothly to `1.0` at spire tip).
pub fn build_tree_pine_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let trunk_bot = [0.34, 0.21, 0.12, 0.0];
    let trunk_top = [0.42, 0.27, 0.15, 0.0];
    // 6-seg tapered trunk (12 side + 6 bottom = 18 tris)
    b.push_cylinder_colored(
        [0.0, 1.5, 0.0],
        0.20,
        0.38,
        3.0,
        6,
        [0.0; 3],
        false,
        true,
        trunk_bot,
        trunk_top,
        0.0,
    );
    // 3 irregular pine tiers (12 seg frustums/cone = 36 + 36 + 24 = 96 tris; total 114 tris)
    b.push_cylinder_colored(
        [0.0, 3.8, 0.0],
        0.55,
        2.65,
        3.2,
        12,
        [0.0, 0.1, 0.0],
        false,
        true,
        [0.14, 0.34, 0.16, 0.26],
        [0.24, 0.50, 0.22, 0.52],
        0.09,
    );
    b.push_cylinder_colored(
        [0.0, 5.7, 0.0],
        0.36,
        2.05,
        3.0,
        12,
        [0.0, 0.65, 0.0],
        false,
        true,
        [0.16, 0.38, 0.18, 0.50],
        [0.28, 0.56, 0.25, 0.78],
        0.09,
    );
    b.push_cylinder_colored(
        [0.0, 7.6, 0.0],
        0.0,
        1.38,
        2.9,
        12,
        [0.0, 1.15, 0.0],
        false,
        true,
        [0.20, 0.44, 0.20, 0.74],
        [0.34, 0.64, 0.28, 1.0],
        0.08,
    );
    b
}

/// Pure-Rust builder for the multi-lobe vertex-colored oak/apple tree (`~140 tris`, base at `y = 0`).
/// `COLOR.a` encodes the wind sway mask (`0.0` trunk, `0.30..1.0` across crown lobes).
pub fn build_tree_oak_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    // 6-seg tapered trunk (12 side tris)
    b.push_cylinder_colored(
        [0.0, 1.5, 0.0],
        0.22,
        0.38,
        3.0,
        6,
        [0.0; 3],
        false,
        false,
        [0.36, 0.23, 0.13, 0.0],
        [0.46, 0.30, 0.17, 0.0],
        0.0,
    );
    // Main central crown: 8x3 = 32 tris
    b.push_sphere_colored(
        [0.0, 4.4, 0.0],
        2.1,
        3.1,
        8,
        3,
        Some([0.20, 0.46, 0.17, 0.45]),
        Some([0.38, 0.70, 0.25, 1.0]),
    );
    // 4 asymmetric side lobes: 4 * (6x3 = 24 tris) = 96 tris -> total 140 tris
    let lobes = [
        ([1.25, 3.9, 0.55], 1.35, 2.0, [0.22, 0.48, 0.18, 0.42], [0.40, 0.72, 0.26, 0.85]),
        ([-1.15, 4.1, 0.75], 1.28, 1.9, [0.18, 0.42, 0.16, 0.40], [0.36, 0.68, 0.24, 0.88]),
        ([0.35, 3.7, -1.25], 1.30, 1.95, [0.17, 0.40, 0.15, 0.34], [0.34, 0.66, 0.24, 0.80]),
        ([-0.75, 4.8, -0.55], 1.15, 1.7, [0.24, 0.52, 0.19, 0.65], [0.44, 0.76, 0.28, 1.0]),
    ];
    for (p, r, h, cb, ct) in lobes {
        b.push_sphere_colored(p, r, h, 6, 3, Some(cb), Some(ct));
    }
    b
}

/// Pure-Rust builder for a unit-base gabled suburban house + overhanging roof in 1 single draw call.
/// Footprint is `1.0 x 1.0` in XZ with wall height `0.62`, gable peak at `1.0`, base at `y = 0.0`.
pub fn build_sub_house_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let wall = [0.95, 0.90, 0.80, 1.0];
    let roof = [0.68, 0.28, 0.22, 1.0];
    let foundation = [0.62, 0.60, 0.57, 1.0];
    let door = [0.40, 0.26, 0.16, 1.0];
    let chimney = [0.66, 0.34, 0.28, 1.0];

    // Wall body (y = 0.04..0.64) + low foundation plinth (y = 0..0.06)
    b.push_box_colored([0.0, 0.03, 0.0], [1.03, 0.06, 1.03], [0.0; 3], foundation);
    b.push_box_colored([0.0, 0.34, 0.0], [1.0, 0.60, 1.0], [0.0; 3], wall);

    // Subtle front door slab (+Z)
    b.push_box_colored([0.0, 0.22, 0.505], [0.22, 0.36, 0.03], [0.0; 3], door);

    // Gable wall triangles at +Z and -Z
    let eave_y = 0.64;
    let peak_y = 1.00;
    b.push_prism_triangle(
        [-0.5, eave_y, 0.5],
        [0.0, peak_y, 0.5],
        [0.5, eave_y, 0.5],
        [0.0, 0.0, 1.0],
        wall,
    );
    b.push_prism_triangle(
        [0.5, eave_y, -0.5],
        [0.0, peak_y, -0.5],
        [-0.5, eave_y, -0.5],
        [0.0, 0.0, -1.0],
        wall,
    );

    // Two pitched overhanging roof slopes
    let slope_angle = (peak_y - eave_y).atan2(0.5);
    let slope_len = ((peak_y - eave_y).powi(2) + 0.5_f32.powi(2)).sqrt() + 0.14;
    b.push_box_colored(
        [-0.28, 0.82, 0.0],
        [slope_len, 0.06, 1.14],
        [0.0, 0.0, slope_angle],
        roof,
    );
    b.push_box_colored(
        [0.28, 0.82, 0.0],
        [slope_len, 0.06, 1.14],
        [0.0, 0.0, -slope_angle],
        roof,
    );

    // Brick chimney
    b.push_box_colored([0.28, 0.90, -0.22], [0.14, 0.32, 0.14], [0.0; 3], chimney);
    b
}

fn make_box_shape(x: f32, y: f32, z: f32) -> Gd<Shape3D> {
    let mut s = BoxShape3D::new_gd();
    s.set_size(Vector3::new(x, y, z));
    s.upcast()
}

fn make_sphere_shape(r: f32) -> Gd<Shape3D> {
    let mut s = SphereShape3D::new_gd();
    s.set_radius(r);
    s.upcast()
}

fn make_cyl_shape(r: f32, h: f32) -> Gd<Shape3D> {
    let mut s = CylinderShape3D::new_gd();
    s.set_radius(r);
    s.set_height(h);
    s.upcast()
}

impl MeshCache {
    pub fn new() -> Self {
        let mut box_buf = MeshBuffer::new();
        box_buf.push_box([0.0; 3], [1.0, 1.0, 1.0], [0.0; 3]);
        let box_unit = box_buf.to_array_mesh();

        let mut cyl8_buf = MeshBuffer::new();
        cyl8_buf.push_cylinder([0.0; 3], 0.5, 0.5, 1.0, 8, [0.0; 3], true, true);
        let cyl_8 = cyl8_buf.to_array_mesh();

        let mut cyl12_buf = MeshBuffer::new();
        cyl12_buf.push_cylinder([0.0; 3], 0.5, 0.5, 1.0, 12, [0.0; 3], true, true);
        let cyl_12 = cyl12_buf.to_array_mesh();

        let mut cone10_buf = MeshBuffer::new();
        cone10_buf.push_cylinder([0.0; 3], 0.0, 0.5, 1.0, 10, [0.0; 3], false, true);
        let cone_10 = cone10_buf.to_array_mesh();

        let mut sph12_buf = MeshBuffer::new();
        sph12_buf.push_sphere_colored([0.0; 3], 0.5, 1.0, 12, 6, None, None);
        let sphere_12x6 = sph12_buf.to_array_mesh();

        let mut sph16_buf = MeshBuffer::new();
        sph16_buf.push_sphere_colored([0.0; 3], 0.5, 1.0, 16, 8, None, None);
        let sphere_16x8 = sph16_buf.to_array_mesh();

        let mut tor_buf = MeshBuffer::new();
        tor_buf.push_torus([0.0; 3], 0.38, 0.12, 12, 6, None);
        let torus_12x6 = tor_buf.to_array_mesh();

        let mut part_buf = MeshBuffer::new();
        part_buf.push_sphere_colored([0.0; 3], 0.5, 1.0, 8, 4, None, None);
        let particle_8x4 = part_buf.to_array_mesh();

        let tree_pine = build_tree_pine_buffer().to_array_mesh();
        let tree_oak = build_tree_oak_buffer().to_array_mesh();
        let sub_house = build_sub_house_buffer().to_array_mesh();

        let box_m: Gd<Mesh> = box_unit.clone().upcast();
        let cyl8_m: Gd<Mesh> = cyl_8.clone().upcast();
        let cyl12_m: Gd<Mesh> = cyl_12.clone().upcast();
        let sph12_m: Gd<Mesh> = sphere_12x6.clone().upcast();

        let prop_templates = HashMap::from([
            (PropKind::MarbleBust, (sph12_m.clone(), make_box_shape(0.62, 1.02, 0.52))),
            (PropKind::Painting, (box_m.clone(), make_box_shape(1.1, 1.3, 0.12))),
            (PropKind::VelvetStanchion, (cyl8_m.clone(), make_cyl_shape(0.20, 0.92))),
            (PropKind::GlassCase, (box_m.clone(), make_box_shape(0.95, 1.55, 0.95))),
            (PropKind::CoffeeCup, (cyl8_m.clone(), make_cyl_shape(0.14, 0.28))),
            (PropKind::Apple, (sph12_m.clone(), make_sphere_shape(0.22))),
            (PropKind::AppleBasket, (cyl12_m.clone(), make_cyl_shape(0.48, 0.58))),
            (PropKind::CiderBarrel, (cyl12_m.clone(), make_cyl_shape(0.44, 0.96))),
            (PropKind::HayBale, (box_m.clone(), make_box_shape(1.15, 0.72, 0.78))),
            (PropKind::MilkCan, (cyl12_m.clone(), make_cyl_shape(0.28, 0.78))),
            (PropKind::SeafoodCrate, (box_m.clone(), make_box_shape(1.0, 0.65, 0.75))),
            (PropKind::FloppyFish, (sph12_m.clone(), make_sphere_shape(0.20))),
            (PropKind::ShoppingCart, (box_m.clone(), make_box_shape(0.75, 0.62, 1.05))),
            (PropKind::CanStack, (cyl12_m.clone(), make_cyl_shape(0.28, 0.62))),
            (PropKind::BeachBall, (sph12_m.clone(), make_sphere_shape(0.42))),
            (PropKind::GrillProp, (sph12_m.clone(), make_sphere_shape(0.42))),
            (PropKind::RedSoloCupProp, (cyl8_m.clone(), make_cyl_shape(0.14, 0.28))),
            (PropKind::PlanetOrb, (sph12_m.clone(), make_sphere_shape(0.55))),
            (PropKind::ModelShip, (box_m.clone(), make_box_shape(0.48, 0.26, 1.1))),
            (PropKind::Cannonball, (sph12_m.clone(), make_sphere_shape(0.28))),
            (PropKind::Barrel, (cyl12_m.clone(), make_cyl_shape(0.44, 0.96))),
            (PropKind::GolfBall, (sph12_m.clone(), make_sphere_shape(0.28))),
            (PropKind::PottedPlant, (cyl8_m.clone(), make_cyl_shape(0.32, 0.84))),
            (PropKind::Instrument, (cyl12_m, make_cyl_shape(0.38, 0.44))),
            (PropKind::Balloon, (sph12_m.clone(), make_sphere_shape(0.42))),
        ]);

        let chicken_shape = make_sphere_shape(0.28);
        let human_shape = make_cyl_shape(0.32, 1.72);
        let npc_templates = HashMap::from([
            (NpcRole::Chicken, (sph12_m.clone(), chicken_shape)),
            (NpcRole::MuseumGuard, (sph12_m.clone(), human_shape.clone())),
            (NpcRole::Farmer, (sph12_m.clone(), human_shape.clone())),
            (NpcRole::Patron, (sph12_m.clone(), human_shape.clone())),
            (NpcRole::Tourist, (sph12_m.clone(), human_shape.clone())),
            (NpcRole::Musician, (sph12_m.clone(), human_shape.clone())),
            (NpcRole::Shopper, (sph12_m, human_shape)),
        ]);

        let ragdoll_shapes = [
            make_sphere_shape(0.24), // 0: pelvis
            make_sphere_shape(0.28), // 1: torso
            make_sphere_shape(0.20), // 2: head
            make_sphere_shape(0.14), // 3: arm
        ];

        Self {
            box_unit,
            cyl_8,
            cyl_12,
            cone_10,
            sphere_12x6,
            sphere_16x8,
            torus_12x6,
            particle_8x4,
            tree_pine,
            tree_oak,
            sub_house,
            prop_templates,
            npc_templates,
            ragdoll_shapes,
        }
    }

    /// Return the cached representative mesh and canonical unit-scale collider for `PropKind`.
    pub fn prop_template(&self, kind: PropKind) -> (Gd<Mesh>, Gd<Shape3D>) {
        if let Some((m, s)) = self.prop_templates.get(&kind) {
            return (m.clone(), s.clone());
        }
        godot_error!("MeshCache: missing prop template for {kind:?}");
        (self.box_unit.clone().upcast(), make_box_shape(0.5, 0.5, 0.5))
    }

    /// Return the cached representative mesh and collider for `NpcRole`.
    pub fn npc_template(&self, role: NpcRole) -> (Gd<Mesh>, Gd<Shape3D>) {
        if let Some((m, s)) = self.npc_templates.get(&role) {
            return (m.clone(), s.clone());
        }
        godot_error!("MeshCache: missing NPC template for {role:?}");
        (self.sphere_12x6.clone().upcast(), make_sphere_shape(0.3))
    }

    /// Return cached sphere collider for a 5-body ragdoll part (`0=pelvis, 1=torso, 2=head, 3=arm`).
    pub fn ragdoll_shape(&self, part_idx: usize) -> Gd<Shape3D> {
        self.ragdoll_shapes[part_idx.min(self.ragdoll_shapes.len() - 1)].clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pine_tree_buffer_hits_low_poly_budget_and_wind_mask() {
        let buf = build_tree_pine_buffer();
        assert_eq!(buf.positions.len(), buf.colors.len());
        assert!((80..=140).contains(&buf.triangle_count()), "tris={}", buf.triangle_count());
        let min_a = buf.colors.iter().map(|c| c[3]).fold(f32::INFINITY, f32::min);
        let max_a = buf.colors.iter().map(|c| c[3]).fold(f32::NEG_INFINITY, f32::max);
        assert!(min_a <= 0.01 && max_a >= 0.99);
    }

    #[test]
    fn oak_tree_buffer_hits_low_poly_budget_and_wind_mask() {
        let buf = build_tree_oak_buffer();
        assert_eq!(buf.positions.len(), buf.colors.len());
        assert!((110..=160).contains(&buf.triangle_count()), "tris={}", buf.triangle_count());
        let min_a = buf.colors.iter().map(|c| c[3]).fold(f32::INFINITY, f32::min);
        let max_a = buf.colors.iter().map(|c| c[3]).fold(f32::NEG_INFINITY, f32::max);
        assert!(min_a <= 0.01 && max_a >= 0.99);
    }

    #[test]
    fn sub_house_buffer_is_single_surface_and_grounded() {
        let buf = build_sub_house_buffer();
        assert_eq!(buf.positions.len(), buf.colors.len());
        assert!(buf.triangle_count() <= 100, "tris={}", buf.triangle_count());
        let min_y = buf.positions.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min);
        assert!(min_y.abs() < 0.01, "house base should sit at y=0, got {min_y}");
    }
}
