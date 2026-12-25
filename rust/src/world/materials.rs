//! Shared procedural textures, shader materials, and stylized PBR palette (GDExtension bridge).
//!
//! Single canonical owner for all `StandardMaterial3D` and `ShaderMaterial` instances across the
//! master island, physics gyms, player rig, gear, props, NPCs, and pooled particle bursts.

use crate::world::island_map::{District, IslandMap, WORLD_D, WORLD_HALF_D, WORLD_HALF_W, WORLD_W};
use godot::builtin::PackedByteArray;
use godot::classes::base_material_3d::{
    CullMode, Feature, Flags, ShadingMode, TextureFilter, TextureParam, Transparency,
};
use godot::classes::image::Format as ImageFormat;
use godot::classes::{Image, ImageTexture, Shader, ShaderMaterial, StandardMaterial3D};
use godot::global::{Error as GodotError, godot_error};
use godot::prelude::*;

const CONTROL_MAP_W_PX: u32 = 1024;
const CONTROL_MAP_H_PX: u32 = 563;
const HIGHWAY_HALF_WIDTH_M: f32 = 8.5;
const SECONDARY_HALF_WIDTH_M: f32 = 4.8;
const RAIL_HALF_WIDTH_M: f32 = 3.6;
const ROAD_SDF_SCALE: f32 = 2.0;
const LAND_BEACH_MASK_SPAN: f32 = 0.11;

/// Canonical slot identifier for indexed `StaticMeshBatcher` buckets backed by `MaterialPalette`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum MaterialKey {
    Marble = 0,
    MarbleDark,
    MuseumFloor,
    Stone,
    StoneDark,
    Brick,
    RedBarn,
    WoodPlank,
    WoodDark,
    WoodLog,
    Gold,
    VelvetRed,
    Steel,
    SteelDark,
    Asphalt,
    GlassCyan,
    GlassDome,
    RoofSlate,
    RoofRed,
    FoliagePine,
    FoliageApple,
    FoliageMeadow,
    TrunkBrown,
    AppleRed,
    HayGold,
    CreamWall,
    PastelBlue,
    PastelYellow,
    PastelCoral,
    PastelMint,
    SkyscraperGlass,
    BridgeRed,
    LighthouseStripe,
    VentMetal,
    HoardGlow,
    CrystalCyan,
    CarnivalStripe,
    RailTie,
    LampGlow,
    TrampolineBlue,
    ParticleUnshaded,
    FurBrown,
    FurCream,
    FurDark,
    PinkNose,
    EyeBlack,
    EyeWhite,
    CupRed,
    CupWhite,
    SkateYellow,
    SkateWheel,
    HardHatYellow,
    SpaceGlass,
    CollarSilver,
    JetpackRed,
    CaptainNavy,
    Skin,
    GuardBlue,
    GuardPants,
    GuardCap,
    FarmerRed,
    FarmerOveralls,
    StrawHat,
    MustacheDark,
    MusicianPurple,
    MusicianPants,
    ShopperPink,
    ShopperTeal,
    PatronBlue,
    PatronPants,
    TouristYellow,
    TouristPants,
    ChickenWhite,
    ChickenComb,
    ChickenBeak,
    CliffRock,
    Bark,
    Cobble,
    Sidewalk,
    VertexColorLit,
}

impl MaterialKey {
    /// Total number of standard PBR slots in `MaterialPalette`.
    pub const COUNT: usize = MaterialKey::VertexColorLit as usize + 1;

    /// Convert a raw slot index back into a `MaterialKey`, if valid.
    pub fn from_slot(slot: usize) -> Option<Self> {
        const ALL: [MaterialKey; MaterialKey::COUNT] = [
            MaterialKey::Marble,
            MaterialKey::MarbleDark,
            MaterialKey::MuseumFloor,
            MaterialKey::Stone,
            MaterialKey::StoneDark,
            MaterialKey::Brick,
            MaterialKey::RedBarn,
            MaterialKey::WoodPlank,
            MaterialKey::WoodDark,
            MaterialKey::WoodLog,
            MaterialKey::Gold,
            MaterialKey::VelvetRed,
            MaterialKey::Steel,
            MaterialKey::SteelDark,
            MaterialKey::Asphalt,
            MaterialKey::GlassCyan,
            MaterialKey::GlassDome,
            MaterialKey::RoofSlate,
            MaterialKey::RoofRed,
            MaterialKey::FoliagePine,
            MaterialKey::FoliageApple,
            MaterialKey::FoliageMeadow,
            MaterialKey::TrunkBrown,
            MaterialKey::AppleRed,
            MaterialKey::HayGold,
            MaterialKey::CreamWall,
            MaterialKey::PastelBlue,
            MaterialKey::PastelYellow,
            MaterialKey::PastelCoral,
            MaterialKey::PastelMint,
            MaterialKey::SkyscraperGlass,
            MaterialKey::BridgeRed,
            MaterialKey::LighthouseStripe,
            MaterialKey::VentMetal,
            MaterialKey::HoardGlow,
            MaterialKey::CrystalCyan,
            MaterialKey::CarnivalStripe,
            MaterialKey::RailTie,
            MaterialKey::LampGlow,
            MaterialKey::TrampolineBlue,
            MaterialKey::ParticleUnshaded,
            MaterialKey::FurBrown,
            MaterialKey::FurCream,
            MaterialKey::FurDark,
            MaterialKey::PinkNose,
            MaterialKey::EyeBlack,
            MaterialKey::EyeWhite,
            MaterialKey::CupRed,
            MaterialKey::CupWhite,
            MaterialKey::SkateYellow,
            MaterialKey::SkateWheel,
            MaterialKey::HardHatYellow,
            MaterialKey::SpaceGlass,
            MaterialKey::CollarSilver,
            MaterialKey::JetpackRed,
            MaterialKey::CaptainNavy,
            MaterialKey::Skin,
            MaterialKey::GuardBlue,
            MaterialKey::GuardPants,
            MaterialKey::GuardCap,
            MaterialKey::FarmerRed,
            MaterialKey::FarmerOveralls,
            MaterialKey::StrawHat,
            MaterialKey::MustacheDark,
            MaterialKey::MusicianPurple,
            MaterialKey::MusicianPants,
            MaterialKey::ShopperPink,
            MaterialKey::ShopperTeal,
            MaterialKey::PatronBlue,
            MaterialKey::PatronPants,
            MaterialKey::TouristYellow,
            MaterialKey::TouristPants,
            MaterialKey::ChickenWhite,
            MaterialKey::ChickenComb,
            MaterialKey::ChickenBeak,
            MaterialKey::CliffRock,
            MaterialKey::Bark,
            MaterialKey::Cobble,
            MaterialKey::Sidewalk,
            MaterialKey::VertexColorLit,
        ];
        ALL.get(slot).copied()
    }
}

/// Shared registry of all shader and PBR materials used across Frizzy Foe.
pub struct MaterialPalette {
    // Shader materials
    pub terrain: Gd<ShaderMaterial>,
    pub sky_shader_mat: Gd<ShaderMaterial>,
    pub foliage_shader_mat: Gd<ShaderMaterial>,
    pub water_ocean: Gd<ShaderMaterial>,
    pub water_river: Gd<ShaderMaterial>,
    pub water_waterfall: Gd<ShaderMaterial>,
    pub water_pool: Gd<ShaderMaterial>,

    // Core architecture & props
    pub marble: Gd<StandardMaterial3D>,
    pub marble_dark: Gd<StandardMaterial3D>,
    pub museum_floor: Gd<StandardMaterial3D>,
    pub stone: Gd<StandardMaterial3D>,
    pub stone_dark: Gd<StandardMaterial3D>,
    pub brick: Gd<StandardMaterial3D>,
    pub red_barn: Gd<StandardMaterial3D>,
    pub wood_plank: Gd<StandardMaterial3D>,
    pub wood_dark: Gd<StandardMaterial3D>,
    pub wood_log: Gd<StandardMaterial3D>,
    pub gold: Gd<StandardMaterial3D>,
    pub velvet_red: Gd<StandardMaterial3D>,
    pub steel: Gd<StandardMaterial3D>,
    pub steel_dark: Gd<StandardMaterial3D>,
    pub asphalt: Gd<StandardMaterial3D>,
    pub glass_cyan: Gd<StandardMaterial3D>,
    pub glass_dome: Gd<StandardMaterial3D>,
    pub roof_slate: Gd<StandardMaterial3D>,
    pub roof_red: Gd<StandardMaterial3D>,
    pub foliage_pine: Gd<StandardMaterial3D>,
    pub foliage_apple: Gd<StandardMaterial3D>,
    pub foliage_meadow: Gd<StandardMaterial3D>,
    pub trunk_brown: Gd<StandardMaterial3D>,
    pub apple_red: Gd<StandardMaterial3D>,
    pub hay_gold: Gd<StandardMaterial3D>,
    pub cream_wall: Gd<StandardMaterial3D>,
    pub pastel_blue: Gd<StandardMaterial3D>,
    pub pastel_yellow: Gd<StandardMaterial3D>,
    pub pastel_coral: Gd<StandardMaterial3D>,
    pub pastel_mint: Gd<StandardMaterial3D>,
    pub skyscraper_glass: Gd<StandardMaterial3D>,
    pub bridge_red: Gd<StandardMaterial3D>,
    pub lighthouse_stripe: Gd<StandardMaterial3D>,
    pub vent_metal: Gd<StandardMaterial3D>,
    pub hoard_glow: Gd<StandardMaterial3D>,
    pub crystal_cyan: Gd<StandardMaterial3D>,
    pub carnival_stripe: Gd<StandardMaterial3D>,
    pub rail_tie: Gd<StandardMaterial3D>,
    pub lamp_glow: Gd<StandardMaterial3D>,
    pub trampoline_blue: Gd<StandardMaterial3D>,
    pub particle_unshaded: Gd<StandardMaterial3D>,

    // Ferret fur & face
    pub fur_brown: Gd<StandardMaterial3D>,
    pub fur_cream: Gd<StandardMaterial3D>,
    pub fur_dark: Gd<StandardMaterial3D>,
    pub pink_nose: Gd<StandardMaterial3D>,
    pub eye_black: Gd<StandardMaterial3D>,
    pub eye_white: Gd<StandardMaterial3D>,

    // Ferret gear
    pub cup_red: Gd<StandardMaterial3D>,
    pub cup_white: Gd<StandardMaterial3D>,
    pub skate_yellow: Gd<StandardMaterial3D>,
    pub skate_wheel: Gd<StandardMaterial3D>,
    pub hard_hat_yellow: Gd<StandardMaterial3D>,
    pub space_glass: Gd<StandardMaterial3D>,
    pub collar_silver: Gd<StandardMaterial3D>,
    pub jetpack_red: Gd<StandardMaterial3D>,
    pub captain_navy: Gd<StandardMaterial3D>,

    // NPCs & chickens
    pub skin: Gd<StandardMaterial3D>,
    pub guard_blue: Gd<StandardMaterial3D>,
    pub guard_pants: Gd<StandardMaterial3D>,
    pub guard_cap: Gd<StandardMaterial3D>,
    pub farmer_red: Gd<StandardMaterial3D>,
    pub farmer_overalls: Gd<StandardMaterial3D>,
    pub straw_hat: Gd<StandardMaterial3D>,
    pub mustache_dark: Gd<StandardMaterial3D>,
    pub musician_purple: Gd<StandardMaterial3D>,
    pub musician_pants: Gd<StandardMaterial3D>,
    pub shopper_pink: Gd<StandardMaterial3D>,
    pub shopper_teal: Gd<StandardMaterial3D>,
    pub patron_blue: Gd<StandardMaterial3D>,
    pub patron_pants: Gd<StandardMaterial3D>,
    pub tourist_yellow: Gd<StandardMaterial3D>,
    pub tourist_pants: Gd<StandardMaterial3D>,
    pub chicken_white: Gd<StandardMaterial3D>,
    pub chicken_comb: Gd<StandardMaterial3D>,
    pub chicken_beak: Gd<StandardMaterial3D>,

    // Terrain-adjacent & paving detail
    pub cliff_rock: Gd<StandardMaterial3D>,
    pub bark: Gd<StandardMaterial3D>,
    pub cobble: Gd<StandardMaterial3D>,
    pub sidewalk: Gd<StandardMaterial3D>,
    pub vertex_color_lit: Gd<StandardMaterial3D>,
}

fn district_to_id(d: District) -> u8 {
    match d {
        District::Ocean => 0,
        District::Frontier => 1,
        District::Rural => 2,
        District::Rurban => 3,
        District::Suburban => 4,
        District::PeriUrban => 5,
        District::Urban => 6,
        District::Megalopolis => 7,
    }
}

fn build_terrain_control_maps(map: &IslandMap, width: u32, height: u32) -> (Vec<u8>, Vec<u8>) {
    let px_count = (width * height) as usize;
    let mut control_rgba = Vec::with_capacity(px_count * 4);
    let mut district_r8 = Vec::with_capacity(px_count);

    for py in 0..height {
        let v = (py as f32 + 0.5) / height as f32;
        let z = -WORLD_HALF_D + v * WORLD_D;
        for px in 0..width {
            let u = (px as f32 + 0.5) / width as f32;
            let x = -WORLD_HALF_W + u * WORLD_W;

            let mask = map.land_mask(x, z);
            let h = map.height(x, z);
            let n = map.normal(x, z);
            let slope = (1.0 - n[1].clamp(0.0, 1.0)).clamp(0.0, 1.0);
            let elev_rock = ((h - 82.0) / 38.0).clamp(0.0, 1.0);
            let slope_rock = ((slope - 0.14) / 0.28).clamp(0.0, 1.0);
            let rock_r = slope_rock.max(elev_rock);

            let district = map.district_at(x, z);
            let dist_id = district_to_id(district);

            // Normalized road/highway/rail SDF (0.0 centerline, 0.5 edge, 1.0 far).
            let hd = map.highway_dist(x, z) / (HIGHWAY_HALF_WIDTH_M * ROAD_SDF_SCALE);
            let sd = map.secondary_road_dist(x, z) / (SECONDARY_HALF_WIDTH_M * ROAD_SDF_SCALE);
            let rd_rail = map.rail_dist(x, z) / (RAIL_HALF_WIDTH_M * ROAD_SDF_SCALE);

            let mut road_sdf = 1.0_f32;
            let mut net_kind = 0_u8;
            if hd < 0.90 {
                road_sdf = hd;
                net_kind = 1;
            } else if rd_rail < 0.88 && rd_rail <= sd {
                road_sdf = rd_rail;
                net_kind = 3;
            } else if sd < 0.86 {
                road_sdf = sd;
                net_kind = 2;
            }

            // Continuous river/beach SDF (0.0 water core, 0.5 bank/shore, 1.0 inland).
            let (rd, rw, _) = map.river_dist(x, z);
            let river_norm = (rd / (rw.max(1.0) * 2.0)).clamp(0.0, 1.0);
            let beach_norm = (mask / LAND_BEACH_MASK_SPAN).clamp(0.0, 1.0);
            let water_sdf = river_norm.min(beach_norm);

            // Continuous pave/urban blend mask (never stores discrete IDs!).
            let base_pave = match district {
                District::Ocean | District::Frontier | District::Rural => 0.0,
                District::Rurban => 0.18,
                District::Suburban => 0.42,
                District::PeriUrban => 0.72,
                District::Urban => 0.90,
                District::Megalopolis => 1.0,
            };
            let pave_a = if net_kind == 1 {
                (base_pave + (1.0 - road_sdf).clamp(0.0, 1.0)).clamp(0.0, 1.0)
            } else {
                base_pave
            };

            control_rgba.push((rock_r.clamp(0.0, 1.0) * 255.0) as u8);
            control_rgba.push((road_sdf.clamp(0.0, 1.0) * 255.0) as u8);
            control_rgba.push((water_sdf.clamp(0.0, 1.0) * 255.0) as u8);
            control_rgba.push((pave_a.clamp(0.0, 1.0) * 255.0) as u8);
            district_r8.push((dist_id & 7) | ((net_kind & 3) << 3));
        }
    }

    (control_rgba, district_r8)
}

fn create_image_texture(
    bytes: &[u8],
    w: u32,
    h: u32,
    format: ImageFormat,
    generate_mipmaps: bool,
    label: &str,
) -> Gd<ImageTexture> {
    let data = PackedByteArray::from(bytes);
    let Some(mut img) = Image::create_from_data(w as i32, h as i32, false, format, &data) else {
        godot_error!("Failed to build procedural image '{label}' ({w}x{h})");
        return ImageTexture::new_gd();
    };
    if generate_mipmaps {
        let err = img.generate_mipmaps();
        if err != GodotError::OK {
            godot_error!("Failed to generate mipmaps for '{label}': {err:?}");
        }
    }
    match ImageTexture::create_from_image(&img) {
        Some(tex) => tex,
        None => {
            godot_error!("Failed to build procedural texture '{label}' ({w}x{h})");
            ImageTexture::new_gd()
        }
    }
}

fn make_solid(r: f32, g: f32, b: f32, rough: f32, metal: f32) -> Gd<StandardMaterial3D> {
    let mut m = StandardMaterial3D::new_gd();
    m.set_albedo(Color::from_rgb(r, g, b));
    m.set_roughness(rough);
    m.set_metallic(metal);
    m
}

fn make_transparent(r: f32, g: f32, b: f32, a: f32, rough: f32, metal: f32) -> Gd<StandardMaterial3D> {
    let mut m = StandardMaterial3D::new_gd();
    m.set_albedo(Color::from_rgba(r, g, b, a));
    m.set_transparency(Transparency::ALPHA);
    m.set_roughness(rough);
    m.set_metallic(metal);
    m
}

fn make_textured(
    rgba: &[u8],
    w: i32,
    h: i32,
    rough: f32,
    metal: f32,
    uv_scale: f32,
    label: &str,
) -> Gd<StandardMaterial3D> {
    let tex = create_image_texture(rgba, w as u32, h as u32, ImageFormat::RGBA8, true, label);
    let mut m = StandardMaterial3D::new_gd();
    m.set_texture(TextureParam::ALBEDO, &tex);
    m.set_texture_filter(TextureFilter::LINEAR_WITH_MIPMAPS_ANISOTROPIC);
    m.set_roughness(rough);
    m.set_metallic(metal);
    m.set_uv1_scale(Vector3::new(uv_scale, uv_scale, 1.0));
    m
}

fn gen_checker_marble(size: i32) -> Vec<u8> {
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let tile = ((x / 16) + (y / 16)) % 2 == 0;
            let vein = (((x as f32 * 0.21 + (y as f32 * 0.17).sin() * 2.4).sin()).abs()) * 14.0;
            let (r, g, b) = if tile {
                (244.0 - vein, 236.0 - vein, 220.0 - vein)
            } else {
                (232.0 - vein, 222.0 - vein, 204.0 - vein)
            };
            let border = x % 16 == 0 || y % 16 == 0;
            let mul = if border { 0.88 } else { 1.0 };
            data.push((r * mul).clamp(0.0, 255.0) as u8);
            data.push((g * mul).clamp(0.0, 255.0) as u8);
            data.push((b * mul).clamp(0.0, 255.0) as u8);
            data.push(255);
        }
    }
    data
}

fn gen_stripes(size: i32, a: [u8; 3], b: [u8; 3], band: i32, horizontal: bool) -> Vec<u8> {
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let k = if horizontal { y } else { x };
            let c = if (k / band) % 2 == 0 { a } else { b };
            data.extend_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    data
}

fn gen_wood_planks(size: i32, base: [u8; 3], dark: [u8; 3]) -> Vec<u8> {
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        let seam = y % 8 == 0;
        let plank_id = y / 8;
        for x in 0..size {
            let grain = ((x as f32 * 0.14 + plank_id as f32 * 1.9).sin() * 0.5 + 0.5) * 0.18;
            let c = if seam { dark } else { base };
            data.push((c[0] as f32 * (0.9 + grain)).clamp(0.0, 255.0) as u8);
            data.push((c[1] as f32 * (0.9 + grain)).clamp(0.0, 255.0) as u8);
            data.push((c[2] as f32 * (0.9 + grain)).clamp(0.0, 255.0) as u8);
            data.push(255);
        }
    }
    data
}

fn gen_skyscraper_windows(size: i32) -> Vec<u8> {
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let wx = x % 16;
            let wy = y % 16;
            if (3..=12).contains(&wx) && (3..=12).contains(&wy) {
                let lit = ((x / 16) * 13 + (y / 16) * 7) % 5 == 0;
                if lit {
                    data.extend_from_slice(&[218, 236, 250, 255]);
                } else {
                    data.extend_from_slice(&[112, 162, 198, 255]);
                }
            } else {
                data.extend_from_slice(&[72, 86, 108, 255]);
            }
        }
    }
    data
}

fn gen_brick(size: i32) -> Vec<u8> {
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        let row = y / 8;
        let offset = if row % 2 == 0 { 0 } else { 8 };
        for x in 0..size {
            let mortar = y % 8 == 0 || (x + offset) % 16 == 0;
            if mortar {
                data.extend_from_slice(&[210, 200, 186, 255]);
            } else {
                let v = ((row * 7 + (x + offset) / 16 * 13) % 5 - 2) * 8;
                data.push((176 + v).clamp(0, 255) as u8);
                data.push((92 + v / 2).clamp(0, 255) as u8);
                data.push((76 + v / 2).clamp(0, 255) as u8);
                data.push(255);
            }
        }
    }
    data
}

fn gen_cobble(size: i32) -> Vec<u8> {
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        let row = y / 8;
        let offset = if row % 2 == 0 { 0 } else { 4 };
        for x in 0..size {
            let mortar = y % 8 == 0 || (x + offset) % 8 == 0;
            if mortar {
                data.extend_from_slice(&[98, 92, 84, 255]);
            } else {
                let v = ((row * 11 + (x + offset) / 8 * 17) % 7 - 3) * 9;
                data.push((158 + v).clamp(0, 255) as u8);
                data.push((150 + v).clamp(0, 255) as u8);
                data.push((138 + v).clamp(0, 255) as u8);
                data.push(255);
            }
        }
    }
    data
}

fn gen_sidewalk(size: i32) -> Vec<u8> {
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let joint = x % 16 == 0 || y % 16 == 0;
            if joint {
                data.extend_from_slice(&[146, 142, 134, 255]);
            } else {
                let speck = ((x * 37 + y * 53) % 7 - 3) * 3;
                data.push((198 + speck).clamp(0, 255) as u8);
                data.push((192 + speck).clamp(0, 255) as u8);
                data.push((180 + speck).clamp(0, 255) as u8);
                data.push(255);
            }
        }
    }
    data
}

fn make_water_mat(
    shader: &Gd<Shader>,
    shallow: Color,
    deep: Color,
    scale: f32,
    height: f32,
    speed: f32,
    flow_y: f32,
    flow_dir: Vector2,
) -> Gd<ShaderMaterial> {
    let mut mat = ShaderMaterial::new_gd();
    mat.set_shader(shader);
    mat.set_shader_parameter("shallow_color", &shallow.to_variant());
    mat.set_shader_parameter("deep_color", &deep.to_variant());
    mat.set_shader_parameter("wave_scale", &scale.to_variant());
    mat.set_shader_parameter("wave_height", &height.to_variant());
    mat.set_shader_parameter("wave_speed", &speed.to_variant());
    mat.set_shader_parameter("flow_speed_y", &flow_y.to_variant());
    mat.set_shader_parameter("flow_dir", &flow_dir.to_variant());
    mat
}

fn make_terrain_mat(map: &IslandMap) -> Gd<ShaderMaterial> {
    let (control_rgba, district_r8) = build_terrain_control_maps(map, CONTROL_MAP_W_PX, CONTROL_MAP_H_PX);
    let control_tex = create_image_texture(
        &control_rgba,
        CONTROL_MAP_W_PX,
        CONTROL_MAP_H_PX,
        ImageFormat::RGBA8,
        false,
        "terrain_control_map",
    );
    let district_tex = create_image_texture(
        &district_r8,
        CONTROL_MAP_W_PX,
        CONTROL_MAP_H_PX,
        ImageFormat::R8,
        false,
        "terrain_district_id_map",
    );

    let shader = load::<Shader>("res://shaders/terrain.gdshader");
    let mut mat = ShaderMaterial::new_gd();
    mat.set_shader(&shader);
    mat.set_shader_parameter("control_tex", &control_tex.to_variant());
    mat.set_shader_parameter("district_id_tex", &district_tex.to_variant());
    mat.set_shader_parameter(
        "world_half_size",
        &Vector2::new(WORLD_HALF_W, WORLD_HALF_D).to_variant(),
    );
    mat
}

fn make_waterfall_mat() -> Gd<ShaderMaterial> {
    let shader = load::<Shader>("res://shaders/waterfall.gdshader");
    let mut mat = ShaderMaterial::new_gd();
    mat.set_shader(&shader);
    mat.set_shader_parameter("top_color", &Color::from_rgba(0.86, 0.97, 1.0, 0.92).to_variant());
    mat.set_shader_parameter("deep_color", &Color::from_rgba(0.22, 0.72, 0.90, 0.90).to_variant());
    mat.set_shader_parameter("foam_color", &Color::from_rgba(0.97, 0.99, 1.0, 0.96).to_variant());
    mat.set_shader_parameter("flow_speed", &2.4_f32.to_variant());
    mat.set_shader_parameter("streak_scale", &6.5_f32.to_variant());
    mat.set_shader_parameter("wobble_amp", &0.20_f32.to_variant());
    mat.set_shader_parameter("billow_strength", &0.55_f32.to_variant());
    mat
}

impl MaterialPalette {
    /// Construct the complete canonical palette, terrain control maps, and shader materials.
    pub fn new(map: &IslandMap) -> Self {
        let terrain = make_terrain_mat(map);

        let sky_shader = load::<Shader>("res://shaders/sky.gdshader");
        let mut sky_shader_mat = ShaderMaterial::new_gd();
        sky_shader_mat.set_shader(&sky_shader);

        let foliage_shader = load::<Shader>("res://shaders/foliage.gdshader");
        let mut foliage_shader_mat = ShaderMaterial::new_gd();
        foliage_shader_mat.set_shader(&foliage_shader);

        let water_shader = load::<Shader>("res://shaders/water.gdshader");
        let water_ocean = make_water_mat(
            &water_shader,
            Color::from_rgba(0.19, 0.72, 0.84, 0.84),
            Color::from_rgba(0.05, 0.34, 0.60, 0.95),
            0.032,
            0.22,
            0.78,
            0.0,
            Vector2::new(0.0, 1.0),
        );
        let water_river = make_water_mat(
            &water_shader,
            Color::from_rgba(0.28, 0.78, 0.88, 0.84),
            Color::from_rgba(0.10, 0.48, 0.70, 0.92),
            0.12,
            0.04,
            1.35,
            1.2,
            Vector2::new(0.0, 1.0),
        );
        let water_waterfall = make_waterfall_mat();
        let water_pool = make_water_mat(
            &water_shader,
            Color::from_rgba(0.22, 0.88, 0.90, 0.80),
            Color::from_rgba(0.08, 0.62, 0.78, 0.90),
            0.25,
            0.02,
            1.05,
            0.0,
            Vector2::new(0.0, 1.0),
        );

        let glass_cyan = make_transparent(0.68, 0.90, 0.98, 0.30, 0.06, 0.20);
        let mut glass_dome = make_transparent(0.62, 0.86, 0.96, 0.44, 0.08, 0.35);
        glass_dome.set_cull_mode(CullMode::DISABLED);

        let mut vent_metal = make_solid(0.38, 0.86, 0.94, 0.32, 0.75);
        vent_metal.set_feature(Feature::EMISSION, true);
        vent_metal.set_emission(Color::from_rgb(0.14, 0.62, 0.72));
        vent_metal.set_emission_energy_multiplier(0.65);

        let mut hoard_glow = make_transparent(1.0, 0.84, 0.24, 0.88, 1.0, 0.0);
        hoard_glow.set_shading_mode(ShadingMode::UNSHADED);

        let mut crystal_cyan = make_solid(0.26, 0.92, 0.98, 0.14, 0.10);
        crystal_cyan.set_feature(Feature::EMISSION, true);
        crystal_cyan.set_emission(Color::from_rgb(0.20, 0.82, 0.98));
        crystal_cyan.set_emission_energy_multiplier(1.6);

        let mut lamp_glow = make_solid(1.0, 0.96, 0.78, 1.0, 0.0);
        lamp_glow.set_shading_mode(ShadingMode::UNSHADED);

        let mut particle_unshaded = make_transparent(1.0, 1.0, 1.0, 1.0, 1.0, 0.0);
        particle_unshaded.set_shading_mode(ShadingMode::UNSHADED);
        particle_unshaded.set_flag(Flags::ALBEDO_FROM_VERTEX_COLOR, true);

        let mut vertex_color_lit = make_solid(1.0, 1.0, 1.0, 0.80, 0.0);
        vertex_color_lit.set_flag(Flags::ALBEDO_FROM_VERTEX_COLOR, true);

        let mut cup_red = make_solid(0.88, 0.14, 0.13, 0.25, 0.05);
        cup_red.set_specular(0.80);

        let space_glass = make_transparent(0.68, 0.90, 1.0, 0.34, 0.08, 0.20);

        Self {
            terrain,
            sky_shader_mat,
            foliage_shader_mat,
            water_ocean,
            water_river,
            water_waterfall,
            water_pool,
            marble: make_solid(0.95, 0.92, 0.86, 0.26, 0.04),
            marble_dark: make_solid(0.76, 0.73, 0.68, 0.35, 0.05),
            museum_floor: make_textured(&gen_checker_marble(64), 64, 64, 0.16, 0.06, 4.0, "museum_floor"),
            stone: make_solid(0.66, 0.64, 0.60, 0.84, 0.0),
            stone_dark: make_solid(0.42, 0.42, 0.44, 0.86, 0.05),
            brick: make_textured(&gen_brick(64), 64, 64, 0.82, 0.0, 3.0, "brick"),
            red_barn: make_textured(
                &gen_wood_planks(64, [186, 48, 42], [116, 26, 22]),
                64,
                64,
                0.76,
                0.0,
                2.0,
                "red_barn",
            ),
            wood_plank: make_textured(
                &gen_wood_planks(64, [168, 122, 76], [104, 72, 42]),
                64,
                64,
                0.78,
                0.0,
                2.0,
                "wood_plank",
            ),
            wood_dark: make_textured(
                &gen_wood_planks(64, [110, 74, 46], [66, 44, 26]),
                64,
                64,
                0.85,
                0.0,
                2.0,
                "wood_dark",
            ),
            wood_log: make_solid(0.48, 0.32, 0.19, 0.90, 0.0),
            gold: make_solid(0.96, 0.78, 0.22, 0.18, 0.92),
            velvet_red: make_solid(0.76, 0.12, 0.18, 0.75, 0.0),
            steel: make_solid(0.72, 0.75, 0.80, 0.28, 0.82),
            steel_dark: make_solid(0.28, 0.31, 0.36, 0.42, 0.78),
            asphalt: make_solid(0.26, 0.28, 0.31, 0.92, 0.0),
            glass_cyan,
            glass_dome,
            roof_slate: make_solid(0.32, 0.36, 0.44, 0.72, 0.10),
            roof_red: make_solid(0.76, 0.26, 0.22, 0.72, 0.05),
            foliage_pine: make_solid(0.22, 0.48, 0.24, 0.86, 0.0),
            foliage_apple: make_solid(0.30, 0.62, 0.24, 0.82, 0.0),
            foliage_meadow: make_solid(0.42, 0.68, 0.28, 0.86, 0.0),
            trunk_brown: make_solid(0.42, 0.28, 0.16, 0.92, 0.0),
            apple_red: make_solid(0.90, 0.18, 0.16, 0.26, 0.0),
            hay_gold: make_solid(0.90, 0.76, 0.30, 0.92, 0.0),
            cream_wall: make_solid(0.95, 0.90, 0.80, 0.78, 0.0),
            pastel_blue: make_solid(0.56, 0.76, 0.92, 0.72, 0.0),
            pastel_yellow: make_solid(0.96, 0.86, 0.48, 0.74, 0.0),
            pastel_coral: make_solid(0.94, 0.58, 0.48, 0.74, 0.0),
            pastel_mint: make_solid(0.58, 0.86, 0.72, 0.74, 0.0),
            skyscraper_glass: make_textured(&gen_skyscraper_windows(128), 128, 128, 0.20, 0.65, 2.0, "skyscraper_glass"),
            bridge_red: make_solid(0.80, 0.24, 0.18, 0.44, 0.32),
            lighthouse_stripe: make_textured(
                &gen_stripes(64, [236, 56, 48], [248, 246, 240], 16, true),
                64,
                64,
                0.50,
                0.0,
                1.0,
                "lighthouse_stripe",
            ),
            vent_metal,
            hoard_glow,
            crystal_cyan,
            carnival_stripe: make_textured(
                &gen_stripes(64, [236, 62, 62], [250, 244, 224], 8, false),
                64,
                64,
                0.55,
                0.0,
                1.0,
                "carnival_stripe",
            ),
            rail_tie: make_solid(0.28, 0.22, 0.18, 0.88, 0.0),
            lamp_glow,
            trampoline_blue: make_solid(0.14, 0.56, 0.88, 0.36, 0.05),
            particle_unshaded,
            fur_brown: make_solid(0.49, 0.31, 0.19, 0.85, 0.0),
            fur_cream: make_solid(0.95, 0.88, 0.76, 0.82, 0.0),
            fur_dark: make_solid(0.24, 0.13, 0.08, 0.85, 0.0),
            pink_nose: make_solid(0.94, 0.56, 0.62, 0.45, 0.0),
            eye_black: make_solid(0.06, 0.06, 0.08, 0.08, 0.0),
            eye_white: make_solid(0.98, 0.98, 1.00, 0.10, 0.0),
            cup_red,
            cup_white: make_solid(0.97, 0.96, 0.94, 0.30, 0.0),
            skate_yellow: make_solid(0.98, 0.82, 0.14, 0.28, 0.05),
            skate_wheel: make_solid(0.92, 0.42, 0.14, 0.45, 0.10),
            hard_hat_yellow: make_solid(0.98, 0.78, 0.08, 0.25, 0.05),
            space_glass,
            collar_silver: make_solid(0.92, 0.94, 0.96, 0.30, 0.60),
            jetpack_red: make_solid(0.90, 0.14, 0.18, 0.25, 0.30),
            captain_navy: make_solid(0.10, 0.16, 0.34, 0.40, 0.10),
            skin: make_solid(0.94, 0.76, 0.62, 0.65, 0.0),
            guard_blue: make_solid(0.22, 0.44, 0.78, 0.75, 0.0),
            guard_pants: make_solid(0.14, 0.20, 0.34, 0.80, 0.0),
            guard_cap: make_solid(0.12, 0.22, 0.46, 0.65, 0.0),
            farmer_red: make_solid(0.84, 0.26, 0.22, 0.75, 0.0),
            farmer_overalls: make_solid(0.20, 0.42, 0.74, 0.80, 0.0),
            straw_hat: make_solid(0.92, 0.78, 0.34, 0.65, 0.0),
            mustache_dark: make_solid(0.22, 0.14, 0.09, 0.90, 0.0),
            musician_purple: make_solid(0.54, 0.28, 0.78, 0.75, 0.0),
            musician_pants: make_solid(0.16, 0.16, 0.20, 0.80, 0.0),
            shopper_pink: make_solid(0.96, 0.54, 0.62, 0.75, 0.0),
            shopper_teal: make_solid(0.24, 0.56, 0.48, 0.80, 0.0),
            patron_blue: make_solid(0.38, 0.68, 0.90, 0.75, 0.0),
            patron_pants: make_solid(0.34, 0.36, 0.42, 0.80, 0.0),
            tourist_yellow: make_solid(0.98, 0.76, 0.26, 0.75, 0.0),
            tourist_pants: make_solid(0.22, 0.46, 0.66, 0.80, 0.0),
            chicken_white: make_solid(0.98, 0.96, 0.92, 0.72, 0.0),
            chicken_comb: make_solid(0.92, 0.16, 0.16, 0.55, 0.0),
            chicken_beak: make_solid(0.98, 0.56, 0.12, 0.45, 0.0),
            cliff_rock: make_solid(0.54, 0.47, 0.40, 0.92, 0.0),
            bark: make_solid(0.36, 0.24, 0.15, 0.94, 0.0),
            cobble: make_textured(&gen_cobble(64), 64, 64, 0.86, 0.0, 2.0, "cobble"),
            sidewalk: make_textured(&gen_sidewalk(64), 64, 64, 0.82, 0.0, 2.0, "sidewalk"),
            vertex_color_lit,
        }
    }

    /// Borrow a canonical `StandardMaterial3D` by `MaterialKey`.
    pub fn material(&self, key: MaterialKey) -> &Gd<StandardMaterial3D> {
        match key {
            MaterialKey::Marble => &self.marble,
            MaterialKey::MarbleDark => &self.marble_dark,
            MaterialKey::MuseumFloor => &self.museum_floor,
            MaterialKey::Stone => &self.stone,
            MaterialKey::StoneDark => &self.stone_dark,
            MaterialKey::Brick => &self.brick,
            MaterialKey::RedBarn => &self.red_barn,
            MaterialKey::WoodPlank => &self.wood_plank,
            MaterialKey::WoodDark => &self.wood_dark,
            MaterialKey::WoodLog => &self.wood_log,
            MaterialKey::Gold => &self.gold,
            MaterialKey::VelvetRed => &self.velvet_red,
            MaterialKey::Steel => &self.steel,
            MaterialKey::SteelDark => &self.steel_dark,
            MaterialKey::Asphalt => &self.asphalt,
            MaterialKey::GlassCyan => &self.glass_cyan,
            MaterialKey::GlassDome => &self.glass_dome,
            MaterialKey::RoofSlate => &self.roof_slate,
            MaterialKey::RoofRed => &self.roof_red,
            MaterialKey::FoliagePine => &self.foliage_pine,
            MaterialKey::FoliageApple => &self.foliage_apple,
            MaterialKey::FoliageMeadow => &self.foliage_meadow,
            MaterialKey::TrunkBrown => &self.trunk_brown,
            MaterialKey::AppleRed => &self.apple_red,
            MaterialKey::HayGold => &self.hay_gold,
            MaterialKey::CreamWall => &self.cream_wall,
            MaterialKey::PastelBlue => &self.pastel_blue,
            MaterialKey::PastelYellow => &self.pastel_yellow,
            MaterialKey::PastelCoral => &self.pastel_coral,
            MaterialKey::PastelMint => &self.pastel_mint,
            MaterialKey::SkyscraperGlass => &self.skyscraper_glass,
            MaterialKey::BridgeRed => &self.bridge_red,
            MaterialKey::LighthouseStripe => &self.lighthouse_stripe,
            MaterialKey::VentMetal => &self.vent_metal,
            MaterialKey::HoardGlow => &self.hoard_glow,
            MaterialKey::CrystalCyan => &self.crystal_cyan,
            MaterialKey::CarnivalStripe => &self.carnival_stripe,
            MaterialKey::RailTie => &self.rail_tie,
            MaterialKey::LampGlow => &self.lamp_glow,
            MaterialKey::TrampolineBlue => &self.trampoline_blue,
            MaterialKey::ParticleUnshaded => &self.particle_unshaded,
            MaterialKey::FurBrown => &self.fur_brown,
            MaterialKey::FurCream => &self.fur_cream,
            MaterialKey::FurDark => &self.fur_dark,
            MaterialKey::PinkNose => &self.pink_nose,
            MaterialKey::EyeBlack => &self.eye_black,
            MaterialKey::EyeWhite => &self.eye_white,
            MaterialKey::CupRed => &self.cup_red,
            MaterialKey::CupWhite => &self.cup_white,
            MaterialKey::SkateYellow => &self.skate_yellow,
            MaterialKey::SkateWheel => &self.skate_wheel,
            MaterialKey::HardHatYellow => &self.hard_hat_yellow,
            MaterialKey::SpaceGlass => &self.space_glass,
            MaterialKey::CollarSilver => &self.collar_silver,
            MaterialKey::JetpackRed => &self.jetpack_red,
            MaterialKey::CaptainNavy => &self.captain_navy,
            MaterialKey::Skin => &self.skin,
            MaterialKey::GuardBlue => &self.guard_blue,
            MaterialKey::GuardPants => &self.guard_pants,
            MaterialKey::GuardCap => &self.guard_cap,
            MaterialKey::FarmerRed => &self.farmer_red,
            MaterialKey::FarmerOveralls => &self.farmer_overalls,
            MaterialKey::StrawHat => &self.straw_hat,
            MaterialKey::MustacheDark => &self.mustache_dark,
            MaterialKey::MusicianPurple => &self.musician_purple,
            MaterialKey::MusicianPants => &self.musician_pants,
            MaterialKey::ShopperPink => &self.shopper_pink,
            MaterialKey::ShopperTeal => &self.shopper_teal,
            MaterialKey::PatronBlue => &self.patron_blue,
            MaterialKey::PatronPants => &self.patron_pants,
            MaterialKey::TouristYellow => &self.tourist_yellow,
            MaterialKey::TouristPants => &self.tourist_pants,
            MaterialKey::ChickenWhite => &self.chicken_white,
            MaterialKey::ChickenComb => &self.chicken_comb,
            MaterialKey::ChickenBeak => &self.chicken_beak,
            MaterialKey::CliffRock => &self.cliff_rock,
            MaterialKey::Bark => &self.bark,
            MaterialKey::Cobble => &self.cobble,
            MaterialKey::Sidewalk => &self.sidewalk,
            MaterialKey::VertexColorLit => &self.vertex_color_lit,
        }
    }

    /// Look up a canonical `StandardMaterial3D` by raw `MaterialKey as usize` slot.
    pub fn material_by_slot(&self, slot: usize) -> Option<&Gd<StandardMaterial3D>> {
        MaterialKey::from_slot(slot).map(|k| self.material(k))
    }
}
