//! Canonical catalog and mesh builder registry for Frizzy Foe's 30 stylized
//! Pixar/chibi islander characters spanning 5 reference sheets (6 characters each).

pub mod animation;
pub mod materials;
pub mod primitives;
pub mod ragdoll_pose;
pub mod sheet1_rural_active;
pub mod sheet2_professions;
pub mod sheet3_everyday;
pub mod sheet4_neighborhood;
pub mod sheet5_kids_cozy;
pub mod skeleton;
pub mod studio;

pub use animation::{
    AnimInputs, AnimLocomotionState, ArmAnimMode, GaitStyle, IdleGesture, PersonAnimProfile,
    PersonAnimState, PersonPose, sample_pose,
};
pub use materials::{
    PersonMaterialSet, PersonMeshSet, SkinnedMeshBuffer, SkinnedPersonMesh, SkinnedPersonNodes,
    apply_pose_to_skeleton, build_godot_skeleton, build_godot_skin, spawn_skinned_person_node,
};
pub use ragdoll_pose::{
    CHICKEN_MESH_OFFSET_Y_M, CHICKEN_RAGDOLL_INERTIA_KG_M2, CHICKEN_RAGDOLL_MASS_KG,
    CHICKEN_RAGDOLL_RADIUS_M, HUMAN_RAGDOLL_JOINT_COUNT, HUMAN_RAGDOLL_JOINTS,
    HUMAN_RAGDOLL_LIMB_BOUNCE, HUMAN_RAGDOLL_LIMB_FRICTION, HUMAN_RAGDOLL_PART_COUNT,
    HUMAN_RAGDOLL_PARTS, HumanRagdollJointSpec, HumanRagdollPart, HumanRagdollPartSpec,
    RagdollColliderShape, compute_ragdoll_person_pose, spawn_pelvis_y_for_spec,
};
pub use skeleton::{PERSON_BONE_COUNT, PersonBone, PersonSkeletonSpec};
use crate::world::builders::NpcRole;

/// All 30 stylized islander characters across the 5 reference sheets.
#[repr(usize)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PersonKind {
    // Sheet 1 — Rural / Outdoors / Active (indices 0..6)
    OrchardFarmer = 0,
    ParkRanger = 1,
    GardenGrandma = 2,
    BbqDad = 3,
    TealJogger = 4,
    StripedKid = 5,

    // Sheet 2 — Professions / City (indices 6..12)
    PoliceOfficer = 6,
    Chef = 7,
    ConstructionWorker = 8,
    OfficeCommuter = 9,
    BeretArtist = 10,
    CameraTourist = 11,

    // Sheet 3 — Everyday Islanders (indices 12..18)
    LavenderShopper = 12,
    MustardHoodieTeen = 13,
    VestGrandpa = 14,
    HeadphoneGirl = 15,
    SunglassesGuy = 16,
    PonytailOverallsGirl = 17,

    // Sheet 4 — Neighborhood / Summer (indices 18..24)
    SkaterBoy = 18,
    YellowRaincoatGirl = 19,
    MintTracksuitGrandma = 20,
    VarsityJacketTeen = 21,
    BackpackGlassesKid = 22,
    SunhatSundressWoman = 23,

    // Sheet 5 — Kids & Cozy (indices 24..30)
    DinoOnesieKid = 24,
    BraidsBookwormGirl = 25,
    PaperPlaneBoy = 26,
    TeddyBearToddler = 27,
    WinterPufferGirl = 28,
    SuperheroCapeKid = 29,
}

impl PersonKind {
    /// Total number of distinct stylized islander characters.
    pub const COUNT: usize = 30;

    /// Total number of 2×3 character reference sheets.
    pub const SHEET_COUNT: usize = 5;

    /// All 30 characters in canonical sheet-major order.
    pub const ALL: [PersonKind; Self::COUNT] = [
        Self::OrchardFarmer,
        Self::ParkRanger,
        Self::GardenGrandma,
        Self::BbqDad,
        Self::TealJogger,
        Self::StripedKid,
        Self::PoliceOfficer,
        Self::Chef,
        Self::ConstructionWorker,
        Self::OfficeCommuter,
        Self::BeretArtist,
        Self::CameraTourist,
        Self::LavenderShopper,
        Self::MustardHoodieTeen,
        Self::VestGrandpa,
        Self::HeadphoneGirl,
        Self::SunglassesGuy,
        Self::PonytailOverallsGirl,
        Self::SkaterBoy,
        Self::YellowRaincoatGirl,
        Self::MintTracksuitGrandma,
        Self::VarsityJacketTeen,
        Self::BackpackGlassesKid,
        Self::SunhatSundressWoman,
        Self::DinoOnesieKid,
        Self::BraidsBookwormGirl,
        Self::PaperPlaneBoy,
        Self::TeddyBearToddler,
        Self::WinterPufferGirl,
        Self::SuperheroCapeKid,
    ];

    /// Zero-based canonical index (`0..30`).
    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Stable snake_case identifier for file names, studio captures, and Godot node names.
    pub const fn slug(self) -> &'static str {
        match self {
            Self::OrchardFarmer => "orchard_farmer",
            Self::ParkRanger => "park_ranger",
            Self::GardenGrandma => "garden_grandma",
            Self::BbqDad => "bbq_dad",
            Self::TealJogger => "teal_jogger",
            Self::StripedKid => "striped_kid",
            Self::PoliceOfficer => "police_officer",
            Self::Chef => "chef",
            Self::ConstructionWorker => "construction_worker",
            Self::OfficeCommuter => "office_commuter",
            Self::BeretArtist => "beret_artist",
            Self::CameraTourist => "camera_tourist",
            Self::LavenderShopper => "lavender_shopper",
            Self::MustardHoodieTeen => "mustard_hoodie_teen",
            Self::VestGrandpa => "vest_grandpa",
            Self::HeadphoneGirl => "headphone_girl",
            Self::SunglassesGuy => "sunglasses_guy",
            Self::PonytailOverallsGirl => "ponytail_overalls_girl",
            Self::SkaterBoy => "skater_boy",
            Self::YellowRaincoatGirl => "yellow_raincoat_girl",
            Self::MintTracksuitGrandma => "mint_tracksuit_grandma",
            Self::VarsityJacketTeen => "varsity_jacket_teen",
            Self::BackpackGlassesKid => "backpack_glasses_kid",
            Self::SunhatSundressWoman => "sunhat_sundress_woman",
            Self::DinoOnesieKid => "dino_onesie_kid",
            Self::BraidsBookwormGirl => "braids_bookworm_girl",
            Self::PaperPlaneBoy => "paper_plane_boy",
            Self::TeddyBearToddler => "teddy_bear_toddler",
            Self::WinterPufferGirl => "winter_puffer_girl",
            Self::SuperheroCapeKid => "superhero_cape_kid",
        }
    }

    /// Human-readable display name.
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::OrchardFarmer => "Orchard Farmer",
            Self::ParkRanger => "Park Ranger",
            Self::GardenGrandma => "Garden Grandma",
            Self::BbqDad => "BBQ Dad",
            Self::TealJogger => "Teal Jogger",
            Self::StripedKid => "Striped Kid",
            Self::PoliceOfficer => "Police Officer",
            Self::Chef => "Chef",
            Self::ConstructionWorker => "Construction Worker",
            Self::OfficeCommuter => "Office Commuter",
            Self::BeretArtist => "Beret Artist",
            Self::CameraTourist => "Camera Tourist",
            Self::LavenderShopper => "Lavender Shopper",
            Self::MustardHoodieTeen => "Mustard Hoodie Teen",
            Self::VestGrandpa => "Vest Grandpa",
            Self::HeadphoneGirl => "Headphone Girl",
            Self::SunglassesGuy => "Sunglasses Guy",
            Self::PonytailOverallsGirl => "Ponytail Overalls Girl",
            Self::SkaterBoy => "Skater Boy",
            Self::YellowRaincoatGirl => "Yellow Raincoat Girl",
            Self::MintTracksuitGrandma => "Mint Tracksuit Grandma",
            Self::VarsityJacketTeen => "Varsity Jacket Teen",
            Self::BackpackGlassesKid => "Backpack Glasses Kid",
            Self::SunhatSundressWoman => "Sunhat Sundress Woman",
            Self::DinoOnesieKid => "Dino Onesie Kid",
            Self::BraidsBookwormGirl => "Braids Bookworm Girl",
            Self::PaperPlaneBoy => "Paper Plane Boy",
            Self::TeddyBearToddler => "Teddy Bear Toddler",
            Self::WinterPufferGirl => "Winter Puffer Girl",
            Self::SuperheroCapeKid => "Superhero Cape Kid",
        }
    }

    /// Zero-based reference sheet index (`0..5`).
    #[inline]
    pub const fn sheet_index(self) -> usize {
        (self as usize) / 6
    }

    /// Return the 6 characters belonging to reference sheet `sheet_idx` (`0..5`).
    pub const fn sheet_kinds(sheet_idx: usize) -> [PersonKind; 6] {
        let base = (sheet_idx % Self::SHEET_COUNT) * 6;
        [
            Self::ALL[base],
            Self::ALL[base + 1],
            Self::ALL[base + 2],
            Self::ALL[base + 3],
            Self::ALL[base + 4],
            Self::ALL[base + 5],
        ]
    }

    /// Target visual standing height in meters (including hair/headgear silhouette).
    pub const fn target_height_m(self) -> f32 {
        match self {
            Self::OrchardFarmer => 1.58,
            Self::ParkRanger => 1.58,
            Self::GardenGrandma => 1.48,
            Self::BbqDad => 1.56,
            Self::TealJogger => 1.52,
            Self::StripedKid => 1.22,
            Self::PoliceOfficer => 1.58,
            Self::Chef => 1.64,
            Self::ConstructionWorker => 1.58,
            Self::OfficeCommuter => 1.54,
            Self::BeretArtist => 1.50,
            Self::CameraTourist => 1.50,
            Self::LavenderShopper => 1.50,
            Self::MustardHoodieTeen => 1.50,
            Self::VestGrandpa => 1.46,
            Self::HeadphoneGirl => 1.50,
            Self::SunglassesGuy => 1.56,
            Self::PonytailOverallsGirl => 1.46,
            Self::SkaterBoy => 1.48,
            Self::YellowRaincoatGirl => 1.24,
            Self::MintTracksuitGrandma => 1.46,
            Self::VarsityJacketTeen => 1.52,
            Self::BackpackGlassesKid => 1.24,
            Self::SunhatSundressWoman => 1.52,
            Self::DinoOnesieKid => 1.26,
            Self::BraidsBookwormGirl => 1.22,
            Self::PaperPlaneBoy => 1.28,
            Self::TeddyBearToddler => 1.04,
            Self::WinterPufferGirl => 1.28,
            Self::SuperheroCapeKid => 1.24,
        }
    }

    /// Map any island [`NpcRole`] plus deterministic `variant_seed` to a sculpted `PersonKind`.
    ///
    /// Returns `None` for `NpcRole::Chicken` (which retains its dedicated chicken mesh); across
    /// the 11 human roles, the union covers all 30/30 `PersonKind` characters.
    pub const fn for_npc_role(role: NpcRole, variant_seed: usize) -> Option<Self> {
        let pool: &[Self] = match role {
            NpcRole::MuseumGuard => &[Self::PoliceOfficer],
            NpcRole::Farmer => &[
                Self::OrchardFarmer,
                Self::GardenGrandma,
                Self::PonytailOverallsGirl,
            ],
            NpcRole::Chef => &[Self::Chef, Self::BbqDad],
            NpcRole::Hiker => &[Self::ParkRanger, Self::TealJogger, Self::WinterPufferGirl],
            NpcRole::Tourist => &[
                Self::CameraTourist,
                Self::SunhatSundressWoman,
                Self::SunglassesGuy,
                Self::BackpackGlassesKid,
                Self::DinoOnesieKid,
                Self::TeddyBearToddler,
            ],
            NpcRole::Shopper => &[
                Self::LavenderShopper,
                Self::YellowRaincoatGirl,
                Self::BraidsBookwormGirl,
                Self::MintTracksuitGrandma,
            ],
            NpcRole::Patron => &[
                Self::VestGrandpa,
                Self::BbqDad,
                Self::GardenGrandma,
                Self::PaperPlaneBoy,
                Self::SuperheroCapeKid,
                Self::StripedKid,
            ],
            NpcRole::Musician => &[
                Self::BeretArtist,
                Self::HeadphoneGirl,
                Self::MustardHoodieTeen,
            ],
            NpcRole::Skater => &[
                Self::SkaterBoy,
                Self::VarsityJacketTeen,
                Self::MustardHoodieTeen,
                Self::StripedKid,
            ],
            NpcRole::Commuter => &[
                Self::OfficeCommuter,
                Self::ConstructionWorker,
                Self::HeadphoneGirl,
                Self::SunglassesGuy,
            ],
            NpcRole::Fisherman => &[
                Self::ParkRanger,
                Self::ConstructionWorker,
                Self::VestGrandpa,
                Self::YellowRaincoatGirl,
            ],
            NpcRole::Chicken => return None,
        };
        Some(pool[variant_seed % pool.len()])
    }

    /// Canonical [`NpcRole`] matching this character's outfit theme (for ragdoll colors & gameplay).
    pub const fn default_npc_role(self) -> NpcRole {
        match self {
            Self::PoliceOfficer => NpcRole::MuseumGuard,
            Self::OrchardFarmer | Self::GardenGrandma | Self::PonytailOverallsGirl => {
                NpcRole::Farmer
            }
            Self::Chef | Self::BbqDad => NpcRole::Chef,
            Self::ParkRanger | Self::TealJogger | Self::WinterPufferGirl => NpcRole::Hiker,
            Self::CameraTourist
            | Self::SunhatSundressWoman
            | Self::SunglassesGuy
            | Self::BackpackGlassesKid
            | Self::DinoOnesieKid
            | Self::TeddyBearToddler => NpcRole::Tourist,
            Self::LavenderShopper
            | Self::YellowRaincoatGirl
            | Self::BraidsBookwormGirl
            | Self::MintTracksuitGrandma => NpcRole::Shopper,
            Self::VestGrandpa
            | Self::PaperPlaneBoy
            | Self::SuperheroCapeKid
            | Self::StripedKid => NpcRole::Patron,
            Self::BeretArtist | Self::HeadphoneGirl | Self::MustardHoodieTeen => NpcRole::Musician,
            Self::SkaterBoy | Self::VarsityJacketTeen => NpcRole::Skater,
            Self::OfficeCommuter | Self::ConstructionWorker => NpcRole::Commuter,
        }
    }
}

/// Build the pure-Rust 4-channel sculpted & skinned mesh for `kind` (grounded at `Y = 0.0`,
/// facing `+Z`, with finalized normalized bone weights and [`PersonSkeletonSpec`]).
pub fn build_person_mesh_set(kind: PersonKind) -> PersonMeshSet {
    let mut set = match kind {
        // Sheet 1 — Rural / Outdoors / Active
        PersonKind::OrchardFarmer => sheet1_rural_active::build_orchard_farmer(),
        PersonKind::ParkRanger => sheet1_rural_active::build_park_ranger(),
        PersonKind::GardenGrandma => sheet1_rural_active::build_garden_grandma(),
        PersonKind::BbqDad => sheet1_rural_active::build_bbq_dad(),
        PersonKind::TealJogger => sheet1_rural_active::build_teal_jogger(),
        PersonKind::StripedKid => sheet1_rural_active::build_striped_kid(),

        // Sheet 2 — Professions / City
        PersonKind::PoliceOfficer => sheet2_professions::build_police_officer(),
        PersonKind::Chef => sheet2_professions::build_chef(),
        PersonKind::ConstructionWorker => sheet2_professions::build_construction_worker(),
        PersonKind::OfficeCommuter => sheet2_professions::build_office_commuter(),
        PersonKind::BeretArtist => sheet2_professions::build_beret_artist(),
        PersonKind::CameraTourist => sheet2_professions::build_camera_tourist(),

        // Sheet 3 — Everyday Islanders
        PersonKind::LavenderShopper => sheet3_everyday::build_lavender_shopper(),
        PersonKind::MustardHoodieTeen => sheet3_everyday::build_mustard_hoodie_teen(),
        PersonKind::VestGrandpa => sheet3_everyday::build_vest_grandpa(),
        PersonKind::HeadphoneGirl => sheet3_everyday::build_headphone_girl(),
        PersonKind::SunglassesGuy => sheet3_everyday::build_sunglasses_guy(),
        PersonKind::PonytailOverallsGirl => sheet3_everyday::build_ponytail_overalls_girl(),

        // Sheet 4 — Neighborhood / Summer
        PersonKind::SkaterBoy => sheet4_neighborhood::build_skater_boy(),
        PersonKind::YellowRaincoatGirl => sheet4_neighborhood::build_yellow_raincoat_girl(),
        PersonKind::MintTracksuitGrandma => sheet4_neighborhood::build_mint_tracksuit_grandma(),
        PersonKind::VarsityJacketTeen => sheet4_neighborhood::build_varsity_jacket_teen(),
        PersonKind::BackpackGlassesKid => sheet4_neighborhood::build_backpack_glasses_kid(),
        PersonKind::SunhatSundressWoman => sheet4_neighborhood::build_sunhat_sundress_woman(),

        // Sheet 5 — Kids & Cozy
        PersonKind::DinoOnesieKid => sheet5_kids_cozy::build_dino_onesie_kid(),
        PersonKind::BraidsBookwormGirl => sheet5_kids_cozy::build_braids_bookworm_girl(),
        PersonKind::PaperPlaneBoy => sheet5_kids_cozy::build_paper_plane_boy(),
        PersonKind::TeddyBearToddler => sheet5_kids_cozy::build_teddy_bear_toddler(),
        PersonKind::WinterPufferGirl => sheet5_kids_cozy::build_winter_puffer_girl(),
        PersonKind::SuperheroCapeKid => sheet5_kids_cozy::build_superhero_cape_kid(),
    };
    set.finalize_skinning();
    set
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn for_npc_role_maps_all_11_human_roles_to_all_30_people_and_keeps_chicken_separate() {
        assert!(PersonKind::for_npc_role(NpcRole::Chicken, 0).is_none());

        let human_roles = [
            NpcRole::MuseumGuard,
            NpcRole::Farmer,
            NpcRole::Patron,
            NpcRole::Tourist,
            NpcRole::Musician,
            NpcRole::Shopper,
            NpcRole::Hiker,
            NpcRole::Chef,
            NpcRole::Skater,
            NpcRole::Commuter,
            NpcRole::Fisherman,
        ];

        let mut covered = [false; PersonKind::COUNT];
        for role in human_roles {
            for seed in 0..16 {
                let kind = PersonKind::for_npc_role(role, seed)
                    .unwrap_or_else(|| panic!("expected Some(PersonKind) for {role:?}"));
                covered[kind.index()] = true;
            }
        }
        for (i, is_covered) in covered.into_iter().enumerate() {
            assert!(
                is_covered,
                "PersonKind::{} ({i}) is not reachable via PersonKind::for_npc_role",
                PersonKind::ALL[i].slug()
            );
        }
    }
}
