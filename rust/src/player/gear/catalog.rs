//! Pure-Rust (Godot-free) canonical catalog of 150 Goat Simulator 3-inspired ferret wearables,
//! 5 equipment slots (30 wearables per slot), zero-allocation 192-bit [`GearMask`], stat
//! multiplier aggregation, and active `[V]` ability loadout management.
//!
//! Pack 3 specifications (`50..100`) live in [`super::catalog_pack3`] and Pack 4 specifications
//! (`100..150`) live in [`super::catalog_pack4`]; both are folded into [`GEAR_CATALOG`] at
//! compile time so gameplay, UI, and unit tests share one authoritative table with zero heap
//! allocations.

use crate::player::gear::catalog_pack3::{GEAR_CATALOG_PACK3, PACK3_GEAR_COUNT};
use crate::player::gear::catalog_pack4::{GEAR_CATALOG_PACK4, PACK4_GEAR_COUNT};

/// Equipment slot on the ferret rig. At most one wearable may be equipped per slot at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum GearSlot {
    Head = 0,
    Face = 1,
    Back = 2,
    Paws = 3,
    Hand = 4,
}

impl GearSlot {
    /// Total number of wearable equipment slots.
    pub const COUNT: usize = 5;

    /// Canonical ordered list of all equipment slots.
    pub const ALL: [GearSlot; Self::COUNT] =
        [Self::Head, Self::Face, Self::Back, Self::Paws, Self::Hand];

    /// Display name for UI panels and slot bars.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Head => "Head",
            Self::Face => "Face",
            Self::Back => "Back",
            Self::Paws => "Paws",
            Self::Hand => "Hand",
        }
    }

    /// Uppercase compact tab label for the Wardrobe filter bar.
    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Head => "HEAD",
            Self::Face => "FACE",
            Self::Back => "BACK",
            Self::Paws => "PAWS",
            Self::Hand => "HAND",
        }
    }

    /// Zero-based slot index (`0..5`).
    pub const fn index(self) -> usize {
        self as usize
    }
}

/// Canonical identifier for all 150 unlockable ferret wearables (exact 30 per slot).
///
/// Indices `0..7` are permanently preserved for the original 7 concept-art items and `[1]`-`[7]`
/// quick hotkeys, indices `0..50` remain pinned for Base/Pack 1/Pack 2 compatibility, and
/// indices `50..100` remain pinned for Pack 3 compatibility.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum GearKind {
    // Original 7 wearables (indices 0..7 preserved strictly).
    RedSoloCup = 0,
    YellowRollerSkates = 1,
    GoldenLadle = 2,
    HardHat = 3,
    SpaceHelmet = 4,
    SodaJetpack = 5,
    CaptainHat = 6,
    // First 13 expanded wearables across all 5 slots (indices 7..20 preserved strictly).
    WizardHat = 7,
    CrownOfChaos = 8,
    LaserVisor = 9,
    GooglyGlasses = 10,
    SnorkelMask = 11,
    RubberDuckFloatie = 12,
    MagnetPack = 13,
    GliderWings = 14,
    SpringBoots = 15,
    MoonFlippers = 16,
    LeafBlower = 17,
    TubaHorn = 18,
    GrapplePlunger = 19,
    // Pack 1: 10 chaos & time-bending wearables (indices 20..30 preserved strictly).
    ChronoGoggles = 20,
    ChronoStopwatch = 21,
    SplatienBlaster = 22,
    FireworksPack = 23,
    DiscoAfro = 24,
    BananaPeelBelt = 25,
    BowlingHelmet = 26,
    GravityBoots = 27,
    ShrinkRayGoggles = 28,
    TornadoTail = 29,
    // Pack 2: 20 fan-favorite wearables bringing every slot to 10 items (indices 30..50).
    FerretzillaHood = 30,
    MimeBeret = 31,
    PsiCraneVisor = 32,
    CryoBreathMask = 33,
    MassScramblerMonocle = 34,
    BubbleWandRing = 35,
    RedDotSpecs = 36,
    HoloHamsterPack = 37,
    WhoopeeCushionPack = 38,
    VendingMachinePack = 39,
    MachSneakers = 40,
    TectonicGreaves = 41,
    ClownShoes = 42,
    SnapBrickSlippers = 43,
    RoombaPaws = 44,
    ShoelaceSneakers = 45,
    WormholeWand = 46,
    MjolnirHammer = 47,
    KatamariCone = 48,
    CheckoutScanner = 49,
    // Pack 3: 50 wearables completing the 100-item catalog (exact 20 per slot, indices 50..100).
    // Head (+10 -> 20 total, indices 50..60)
    NanoNoodleHelmet = 50,
    ShadowDookHeadband = 51,
    TeslaStaticHelmet = 52,
    RoosterCrown = 53,
    PinataSombrero = 54,
    ConductorCap = 55,
    BeehiveWig = 56,
    WifiRouterCrown = 57,
    TinfoilHat = 58,
    TrafficWardenCap = 59,
    // Face (+10 -> 20 total, indices 60..70)
    QuantumSwapShades = 60,
    PhaseShiftVisor = 61,
    WatermelonSmile = 62,
    PartyKazooMask = 63,
    FrogTongueSnout = 64,
    SpaghettiMustache = 65,
    BedsheetGhostMask = 66,
    SnoozeSleepMask = 67,
    RingLightShades = 68,
    HoaReadingGlasses = 69,
    // Back (+10 -> 20 total, indices 70..80)
    RecallLoopThruster = 70,
    ElasticNoodleRig = 71,
    JumpPadDispenser = 72,
    PocketVoidPack = 73,
    PopcornKettlePack = 74,
    TubeManPack = 75,
    BubbleWrapCape = 76,
    EspressoIvPack = 77,
    SockThiefCape = 78,
    VelvetRopeBelt = 79,
    // Paws (+10 -> 20 total, indices 80..90)
    MagClingWalkers = 80,
    HorizonFlipperPaws = 81,
    ZeroFrictionBooties = 82,
    HardLightPaws = 83,
    SharkChompSlippers = 84,
    JackInBoxClogs = 85,
    WaffleIronStompers = 86,
    DadSocksSandals = 87,
    WetCementBoots = 88,
    DiggingPaws = 89,
    // Hand (+10 -> 20 total, indices 90..100)
    BoomerangDisc = 90,
    HyperWinchCoupler = 91,
    HeliumBalloonBunch = 92,
    CustardPiePlatter = 93,
    RubberChicken = 94,
    GiantFoamFinger = 95,
    DadBbqTongs = 96,
    KaraokeMic = 97,
    TaxAuditBriefcase = 98,
    EndlessReceipt = 99,
    // Pack 4: 50 wearables expanding the catalog to 150 items (exact 30 per slot, indices 100..150).
    // Head (+10 -> 30 total, indices 100..110)
    PinballBumperCrown = 100,
    StormcloudBeanie = 101,
    DominoTopHat = 102,
    JugglerJesterCap = 103,
    CuckooClockHelm = 104,
    MoleMinerHelmet = 105,
    OrbitalDishBeanie = 106,
    PuppeteerBeret = 107,
    ChopperBeanie = 108,
    VolcanoTikiCrown = 109,
    // Face (+10 -> 30 total, indices 110..120)
    KaleidoscopeGoggles = 110,
    XRayBlueprintSpecs = 111,
    AuctioneerMonocle = 112,
    PeriscopeVisor = 113,
    Cinema3DGlasses = 114,
    ArcWelderMask = 115,
    OperaSniperGlasses = 116,
    SudsFoamBeard = 117,
    HypnoParadeSpecs = 118,
    ThermalLockNvgs = 119,
    // Back (+10 -> 30 total, indices 120..130)
    SeesawPlankPack = 120,
    ConveyorBeltPack = 121,
    ChromeToasterPack = 122,
    StuntKitePack = 123,
    ZiplineSpoolPack = 124,
    PaintballSentryPack = 125,
    StuntRampPack = 126,
    BouncyCastlePack = 127,
    HotPotatoBombPack = 128,
    RailCannonPack = 129,
    // Paws (+10 -> 30 total, indices 130..140)
    IceRinkBlades = 130,
    SuctionOctoPaws = 131,
    QuicksandSandals = 132,
    VelcroStackSocks = 133,
    MeteorCraterBoots = 134,
    TapDanceOxfords = 135,
    CoasterLoopSkates = 136,
    CircusStiltPaws = 137,
    PinballFlipperShoes = 138,
    BubbleElevatorBoots = 139,
    // Hand (+10 -> 30 total, indices 140..150)
    AnglerFishingRod = 140,
    WreckingBallCrane = 141,
    CometYoYo = 142,
    AlpineCheeseWheel = 143,
    BoxingGloveTrap = 144,
    MaestroBaton = 145,
    PartyDroneRemote = 146,
    CartoonPaintRoller = 147,
    TitanSlingshot = 148,
    ChaosSnowglobe = 149,
}

/// Zero-allocation 192-bit bitmask of wearable indices (`0..192`), backing all 150 [`GearKind`]
/// items cleanly across three `u64` words without heap allocation or shift overflow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct GearMask([u64; 3]);

impl GearMask {
    /// Empty bitmask with zero wearables set.
    pub const EMPTY: Self = Self([0, 0, 0]);

    /// Construct a [`GearMask`] from three little-endian 64-bit words (`[0..64, 64..128, 128..192]`).
    pub const fn from_words(words: [u64; 3]) -> Self {
        Self(words)
    }

    /// Return the three underlying 64-bit words (`[lo, mid, hi]`).
    pub const fn words(self) -> [u64; 3] {
        self.0
    }

    /// Bits `0..64` (catalog indices `0..64`).
    pub const fn lo(self) -> u64 {
        self.0[0]
    }

    /// Bits `64..128` (catalog indices `64..128`).
    pub const fn mid(self) -> u64 {
        self.0[1]
    }

    /// Bits `128..192` (catalog indices `128..192`).
    pub const fn hi(self) -> u64 {
        self.0[2]
    }

    /// Returns `true` when zero wearable bits are set.
    pub const fn is_empty(self) -> bool {
        self.0[0] == 0 && self.0[1] == 0 && self.0[2] == 0
    }

    /// Returns `true` if bit `index` (`0..192`) is set; out-of-range indices return `false`.
    pub const fn has_bit(self, index: usize) -> bool {
        let word = index >> 6;
        if word >= 3 {
            return false;
        }
        (self.0[word] & (1_u64 << (index & 63))) != 0
    }

    /// Returns `true` if `kind` is set in this mask.
    pub const fn contains(self, kind: GearKind) -> bool {
        self.has_bit(kind as usize)
    }

    /// Set the bit corresponding to `kind`.
    pub fn set(&mut self, kind: GearKind) {
        self.set_bit(kind as usize);
    }

    /// Set bit `index` (`0..192`); out-of-range indices are safely ignored.
    pub fn set_bit(&mut self, index: usize) {
        let word = index >> 6;
        if word < 3 {
            self.0[word] |= 1_u64 << (index & 63);
        }
    }

    /// Count total set bits across all 192 bit positions.
    pub const fn count_ones(self) -> u32 {
        self.0[0].count_ones() + self.0[1].count_ones() + self.0[2].count_ones()
    }
}

/// Static specification for one wearable item: identity, UI copy, ability timing, and passive perks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GearSpec {
    pub kind: GearKind,
    pub slot: GearSlot,
    pub name: &'static str,
    pub short_key_label: &'static str,
    pub tagline: &'static str,
    pub ability_name: &'static str,
    pub ability_desc: &'static str,
    pub control_hint: &'static str,
    pub passive_summary: &'static str,
    pub cooldown_secs: f32,
    pub active_duration_secs: f32,
    pub accent_rgb: [f32; 3],
    pub speed_mult: f32,
    pub gravity_mult: f32,
    pub attack_impulse_mult: f32,
    pub swim_mult: f32,
    pub jump_vel_mult: f32,
    pub chaos_score_mult: f32,
    pub dook_radius_mult: f32,
    pub prop_push_mult: f32,
    pub grants_glider: bool,
    pub grants_bouncy_ragdoll: bool,
}

const HEAD_SLOT_ITEMS: [GearKind; 30] = [
    GearKind::RedSoloCup,
    GearKind::HardHat,
    GearKind::SpaceHelmet,
    GearKind::CaptainHat,
    GearKind::WizardHat,
    GearKind::CrownOfChaos,
    GearKind::DiscoAfro,
    GearKind::BowlingHelmet,
    GearKind::FerretzillaHood,
    GearKind::MimeBeret,
    GearKind::NanoNoodleHelmet,
    GearKind::ShadowDookHeadband,
    GearKind::TeslaStaticHelmet,
    GearKind::RoosterCrown,
    GearKind::PinataSombrero,
    GearKind::ConductorCap,
    GearKind::BeehiveWig,
    GearKind::WifiRouterCrown,
    GearKind::TinfoilHat,
    GearKind::TrafficWardenCap,
    GearKind::PinballBumperCrown,
    GearKind::StormcloudBeanie,
    GearKind::DominoTopHat,
    GearKind::JugglerJesterCap,
    GearKind::CuckooClockHelm,
    GearKind::MoleMinerHelmet,
    GearKind::OrbitalDishBeanie,
    GearKind::PuppeteerBeret,
    GearKind::ChopperBeanie,
    GearKind::VolcanoTikiCrown,
];

const FACE_SLOT_ITEMS: [GearKind; 30] = [
    GearKind::LaserVisor,
    GearKind::GooglyGlasses,
    GearKind::SnorkelMask,
    GearKind::ChronoGoggles,
    GearKind::ShrinkRayGoggles,
    GearKind::PsiCraneVisor,
    GearKind::CryoBreathMask,
    GearKind::MassScramblerMonocle,
    GearKind::BubbleWandRing,
    GearKind::RedDotSpecs,
    GearKind::QuantumSwapShades,
    GearKind::PhaseShiftVisor,
    GearKind::WatermelonSmile,
    GearKind::PartyKazooMask,
    GearKind::FrogTongueSnout,
    GearKind::SpaghettiMustache,
    GearKind::BedsheetGhostMask,
    GearKind::SnoozeSleepMask,
    GearKind::RingLightShades,
    GearKind::HoaReadingGlasses,
    GearKind::KaleidoscopeGoggles,
    GearKind::XRayBlueprintSpecs,
    GearKind::AuctioneerMonocle,
    GearKind::PeriscopeVisor,
    GearKind::Cinema3DGlasses,
    GearKind::ArcWelderMask,
    GearKind::OperaSniperGlasses,
    GearKind::SudsFoamBeard,
    GearKind::HypnoParadeSpecs,
    GearKind::ThermalLockNvgs,
];

const BACK_SLOT_ITEMS: [GearKind; 30] = [
    GearKind::SodaJetpack,
    GearKind::RubberDuckFloatie,
    GearKind::MagnetPack,
    GearKind::GliderWings,
    GearKind::FireworksPack,
    GearKind::BananaPeelBelt,
    GearKind::TornadoTail,
    GearKind::HoloHamsterPack,
    GearKind::WhoopeeCushionPack,
    GearKind::VendingMachinePack,
    GearKind::RecallLoopThruster,
    GearKind::ElasticNoodleRig,
    GearKind::JumpPadDispenser,
    GearKind::PocketVoidPack,
    GearKind::PopcornKettlePack,
    GearKind::TubeManPack,
    GearKind::BubbleWrapCape,
    GearKind::EspressoIvPack,
    GearKind::SockThiefCape,
    GearKind::VelvetRopeBelt,
    GearKind::SeesawPlankPack,
    GearKind::ConveyorBeltPack,
    GearKind::ChromeToasterPack,
    GearKind::StuntKitePack,
    GearKind::ZiplineSpoolPack,
    GearKind::PaintballSentryPack,
    GearKind::StuntRampPack,
    GearKind::BouncyCastlePack,
    GearKind::HotPotatoBombPack,
    GearKind::RailCannonPack,
];

const PAWS_SLOT_ITEMS: [GearKind; 30] = [
    GearKind::YellowRollerSkates,
    GearKind::SpringBoots,
    GearKind::MoonFlippers,
    GearKind::GravityBoots,
    GearKind::MachSneakers,
    GearKind::TectonicGreaves,
    GearKind::ClownShoes,
    GearKind::SnapBrickSlippers,
    GearKind::RoombaPaws,
    GearKind::ShoelaceSneakers,
    GearKind::MagClingWalkers,
    GearKind::HorizonFlipperPaws,
    GearKind::ZeroFrictionBooties,
    GearKind::HardLightPaws,
    GearKind::SharkChompSlippers,
    GearKind::JackInBoxClogs,
    GearKind::WaffleIronStompers,
    GearKind::DadSocksSandals,
    GearKind::WetCementBoots,
    GearKind::DiggingPaws,
    GearKind::IceRinkBlades,
    GearKind::SuctionOctoPaws,
    GearKind::QuicksandSandals,
    GearKind::VelcroStackSocks,
    GearKind::MeteorCraterBoots,
    GearKind::TapDanceOxfords,
    GearKind::CoasterLoopSkates,
    GearKind::CircusStiltPaws,
    GearKind::PinballFlipperShoes,
    GearKind::BubbleElevatorBoots,
];

const HAND_SLOT_ITEMS: [GearKind; 30] = [
    GearKind::GoldenLadle,
    GearKind::LeafBlower,
    GearKind::TubaHorn,
    GearKind::GrapplePlunger,
    GearKind::ChronoStopwatch,
    GearKind::SplatienBlaster,
    GearKind::WormholeWand,
    GearKind::MjolnirHammer,
    GearKind::KatamariCone,
    GearKind::CheckoutScanner,
    GearKind::BoomerangDisc,
    GearKind::HyperWinchCoupler,
    GearKind::HeliumBalloonBunch,
    GearKind::CustardPiePlatter,
    GearKind::RubberChicken,
    GearKind::GiantFoamFinger,
    GearKind::DadBbqTongs,
    GearKind::KaraokeMic,
    GearKind::TaxAuditBriefcase,
    GearKind::EndlessReceipt,
    GearKind::AnglerFishingRod,
    GearKind::WreckingBallCrane,
    GearKind::CometYoYo,
    GearKind::AlpineCheeseWheel,
    GearKind::BoxingGloveTrap,
    GearKind::MaestroBaton,
    GearKind::PartyDroneRemote,
    GearKind::CartoonPaintRoller,
    GearKind::TitanSlingshot,
    GearKind::ChaosSnowglobe,
];

const SPEED_MULT_MIN: f32 = 0.50;
const SPEED_MULT_MAX: f32 = 2.20;
const GRAVITY_MULT_MIN: f32 = 0.30;
const GRAVITY_MULT_MAX: f32 = 1.50;
const ATTACK_IMPULSE_MULT_MIN: f32 = 0.50;
const ATTACK_IMPULSE_MULT_MAX: f32 = 4.00;
const SWIM_MULT_MIN: f32 = 1.00;
const SWIM_MULT_MAX: f32 = 3.20;
const JUMP_VEL_MULT_MIN: f32 = 1.00;
const JUMP_VEL_MULT_MAX: f32 = 1.85;
const CHAOS_SCORE_MULT_MIN: f32 = 1.00;
const CHAOS_SCORE_MULT_MAX: f32 = 2.50;
const DOOK_RADIUS_MULT_MIN: f32 = 1.00;
const DOOK_RADIUS_MULT_MAX: f32 = 2.50;
const PROP_PUSH_MULT_MIN: f32 = 1.00;
const PROP_PUSH_MULT_MAX: f32 = 3.00;

const BASE_GEAR_COUNT: usize = 50;

/// Base + Pack 1 + Pack 2 specifications (`0..50`); Pack 3 (`50..100`) lives in `catalog_pack3`.
const GEAR_CATALOG_BASE: [GearSpec; BASE_GEAR_COUNT] = [
    GearSpec {
        kind: GearKind::RedSoloCup,
        slot: GearSlot::Head,
        name: "Red Solo Cup",
        short_key_label: "1:Cup",
        tagline: "Peak backyard party headwear, slightly sticky.",
        ability_name: "Party Popper",
        ability_desc: "Detonate a 7.5 m confetti shockwave that pops props skyward and startles nearby citizens.",
        control_hint: "[V] Trigger Ability",
        passive_summary: "+15% Chaos Score, +15% Dook Radius",
        cooldown_secs: 2.5,
        active_duration_secs: 0.0,
        accent_rgb: [0.92, 0.22, 0.20],
        speed_mult: 1.0,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.15,
        dook_radius_mult: 1.15,
        prop_push_mult: 1.0,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::YellowRollerSkates,
        slot: GearSlot::Paws,
        name: "Roller Skates",
        short_key_label: "2:Skates",
        tagline: "Four bright yellow boots with zero brakes.",
        ability_name: "Turbo Carve",
        ability_desc: "Ignite a 2.2 s high-speed skating surge that lets you drift-carve right through clutter.",
        control_hint: "[V] Trigger Ability",
        passive_summary: "1.65x Move Speed, +25% Prop Push, Drift Momentum",
        cooldown_secs: 3.0,
        active_duration_secs: 2.2,
        accent_rgb: [0.98, 0.82, 0.16],
        speed_mult: 1.65,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.0,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.25,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::GoldenLadle,
        slot: GearSlot::Hand,
        name: "Golden Ladle",
        short_key_label: "3:Ladle",
        tagline: "Fine dining utensil repurposed for orbital launches.",
        ability_name: "Grand Slam Whack",
        ability_desc: "Spin a blazing 360-degree whirlwind slam that bats every prop and NPC within 5.5 m.",
        control_hint: "[V] Trigger Ability",
        passive_summary: "1.55x Attack Impulse, +20% Prop Push",
        cooldown_secs: 2.8,
        active_duration_secs: 0.45,
        accent_rgb: [0.98, 0.78, 0.22],
        speed_mult: 1.0,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.55,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.0,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.20,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::HardHat,
        slot: GearSlot::Head,
        name: "Hard Hat",
        short_key_label: "4:HardHat",
        tagline: "OSHA-rated for headfirst demolition work.",
        ability_name: "Wrecking Ram",
        ability_desc: "Lower your helmet and bull-rush forward for 1.1 s, plowing heavy props and crowds aside.",
        control_hint: "[V] Trigger Ability",
        passive_summary: "1.85x Attack Impulse, +65% Prop Push Power",
        cooldown_secs: 3.2,
        active_duration_secs: 1.1,
        accent_rgb: [0.98, 0.74, 0.08],
        speed_mult: 1.0,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.85,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.0,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.65,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::SpaceHelmet,
        slot: GearSlot::Head,
        name: "Space Helmet",
        short_key_label: "5:Space",
        tagline: "One small hop for a ferret, one giant mess for the island.",
        ability_name: "Zero-G Bubble",
        ability_desc: "Project an 11 m anti-gravity dome for 3.5 s that gently floats props and NPCs skyward.",
        control_hint: "[V] Trigger Ability",
        passive_summary: "0.46x Low-Gravity Lunar Physics",
        cooldown_secs: 6.0,
        active_duration_secs: 3.5,
        accent_rgb: [0.38, 0.86, 0.98],
        speed_mult: 1.0,
        gravity_mult: 0.46,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.0,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.0,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::SodaJetpack,
        slot: GearSlot::Back,
        name: "Soda Jetpack",
        short_key_label: "6:Jetpack",
        tagline: "Shaken two-liter bottles strapped with duct tape.",
        ability_name: "Fizz Boost",
        ability_desc: "Uncork a foamy rocket super-surge upward and forward, blasting nearby clutter with exhaust.",
        control_hint: "[V] Fizz Boost  •  Hold [Space] for Rocket Thrust",
        passive_summary: "Hold [Space] for Rocket Thrust, +10% Jump Boost",
        cooldown_secs: 3.5,
        active_duration_secs: 0.0,
        accent_rgb: [0.92, 0.24, 0.28],
        speed_mult: 1.0,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.10,
        chaos_score_mult: 1.0,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.0,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::CaptainHat,
        slot: GearSlot::Head,
        name: "Captain Hat",
        short_key_label: "7:Captain",
        tagline: "Commands respect on docks, ferries, and dry land.",
        ability_name: "Broadside Barrage",
        ability_desc: "Fire a booming cannonball salvo 16 m ahead that scatters props and tumbles bystanders.",
        control_hint: "[V] Trigger Ability",
        passive_summary: "1.80x Swim Speed, +15% Chaos Score",
        cooldown_secs: 4.5,
        active_duration_secs: 0.0,
        accent_rgb: [0.22, 0.44, 0.82],
        speed_mult: 1.0,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.80,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.15,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.0,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::WizardHat,
        slot: GearSlot::Head,
        name: "Wizard Hat",
        short_key_label: "Wizard",
        tagline: "Pointy felt, dubious incantations, stellar chaos.",
        ability_name: "Arcane Blink",
        ability_desc: "Blink 9 m forward in a starlight vortex, launching props and NPCs at both origin and arrival.",
        control_hint: "[V] Trigger Ability",
        passive_summary: "+15% Chaos Score, +25% Dook Radius",
        cooldown_secs: 4.0,
        active_duration_secs: 0.0,
        accent_rgb: [0.64, 0.34, 0.94],
        speed_mult: 1.0,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.15,
        dook_radius_mult: 1.25,
        prop_push_mult: 1.0,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::CrownOfChaos,
        slot: GearSlot::Head,
        name: "Crown of Chaos",
        short_key_label: "Crown",
        tagline: "Heavy is the tiny head that dooks the island.",
        ability_name: "Royal Edict",
        ability_desc: "Command a 14 m golden shockwave that sends every nearby citizen into instant mass panic.",
        control_hint: "[V] Trigger Ability",
        passive_summary: "+45% Chaos Score, +20% Dook Radius",
        cooldown_secs: 5.0,
        active_duration_secs: 0.0,
        accent_rgb: [1.0, 0.84, 0.24],
        speed_mult: 1.0,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.45,
        dook_radius_mult: 1.20,
        prop_push_mult: 1.0,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::LaserVisor,
        slot: GearSlot::Face,
        name: "Laser Visor",
        short_key_label: "Visor",
        tagline: "Unregulated ruby optics for pinpoint mayhem.",
        ability_name: "Cyclops Zapper",
        ability_desc: "Fire a 22 m ruby laser beam that blasts props and ragdolls NPCs straight along the line.",
        control_hint: "[V] Trigger Ability",
        passive_summary: "+20% Attack Impulse, +15% Chaos Score",
        cooldown_secs: 2.8,
        active_duration_secs: 0.45,
        accent_rgb: [0.98, 0.18, 0.28],
        speed_mult: 1.0,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.20,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.15,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.0,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::GooglyGlasses,
        slot: GearSlot::Face,
        name: "Googly Glasses",
        short_key_label: "Googly",
        tagline: "Unblinking oversized plastic pupils of pure bewilderment.",
        ability_name: "Hypno-Dook",
        ability_desc: "Emit an 11 m dizzying war-dance pulse that pulls props and wobbling NPCs swirling inward.",
        control_hint: "[V] Trigger Ability",
        passive_summary: "+65% Dook Radius, +15% Chaos Score",
        cooldown_secs: 3.8,
        active_duration_secs: 0.0,
        accent_rgb: [0.94, 0.42, 0.86],
        speed_mult: 1.0,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.15,
        dook_radius_mult: 1.65,
        prop_push_mult: 1.0,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::SnorkelMask,
        slot: GearSlot::Face,
        name: "Snorkel Mask",
        short_key_label: "Snorkel",
        tagline: "Equally ready for backyard pools and ocean surf.",
        ability_name: "Tidal Geyser",
        ability_desc: "Erupt a pressurized water geyser beneath your paws, sky-launching you and nearby clutter.",
        control_hint: "[V] Trigger Ability",
        passive_summary: "+55% Swim Speed, +20% Jump Boost",
        cooldown_secs: 4.2,
        active_duration_secs: 0.0,
        accent_rgb: [0.16, 0.82, 0.90],
        speed_mult: 1.0,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.55,
        jump_vel_mult: 1.20,
        chaos_score_mult: 1.0,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.0,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::RubberDuckFloatie,
        slot: GearSlot::Back,
        name: "Rubber Duck Floatie",
        short_key_label: "Duck",
        tagline: "Squeaky inflatable armor engineered for ricochets.",
        ability_name: "Mega Bounce",
        ability_desc: "Release an elastic squeak-pulse that bounces nearby props and springs you high into the air.",
        control_hint: "[V] Trigger Ability",
        passive_summary: "Bouncy Ragdoll Physics, +40% Swim Speed",
        cooldown_secs: 3.2,
        active_duration_secs: 0.0,
        accent_rgb: [0.99, 0.86, 0.18],
        speed_mult: 1.0,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.40,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.0,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.0,
        grants_glider: false,
        grants_bouncy_ragdoll: true,
    },
    GearSpec {
        kind: GearKind::MagnetPack,
        slot: GearSlot::Back,
        name: "Magnet Pack",
        short_key_label: "Magnet",
        tagline: "Industrial horseshoe coils strapped to one small mammal.",
        ability_name: "Ferret Singularity",
        ability_desc: "Spin a 4.0 s orbital vortex pulling props and NPCs around you, then fling the whole swarm!",
        control_hint: "[V] Trigger Ability",
        passive_summary: "+30% Prop Push, +15% Chaos Score",
        cooldown_secs: 7.0,
        active_duration_secs: 4.0,
        accent_rgb: [0.24, 0.72, 0.98],
        speed_mult: 1.0,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.15,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.30,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::GliderWings,
        slot: GearSlot::Back,
        name: "Glider Wings",
        short_key_label: "Glider",
        tagline: "Canvas, balsa spars, and questionable aerodynamics.",
        ability_name: "Thermal Soar",
        ability_desc: "Beat your wings for an updraft burst, then hold [Space] mid-air to glide across districts.",
        control_hint: "[V] Thermal Soar  •  Hold [Space] Mid-Air to Glide",
        passive_summary: "Hold [Space] to Glide, -25% Gravity",
        cooldown_secs: 3.5,
        active_duration_secs: 0.0,
        accent_rgb: [0.96, 0.62, 0.24],
        speed_mult: 1.0,
        gravity_mult: 0.75,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.0,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.0,
        grants_glider: true,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::SpringBoots,
        slot: GearSlot::Paws,
        name: "Spring Boots",
        short_key_label: "Springs",
        tagline: "Four heavy-duty coil springs and zero ankle support.",
        ability_name: "Pogo Slam",
        ability_desc: "Vault sky-high on mega coils and unleash an 8.5 m ground-pound shockwave on touchdown.",
        control_hint: "[V] Trigger Ability",
        passive_summary: "+55% Jump Velocity, Bouncy Ragdoll",
        cooldown_secs: 3.6,
        active_duration_secs: 3.5,
        accent_rgb: [0.92, 0.34, 0.22],
        speed_mult: 1.0,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.55,
        chaos_score_mult: 1.0,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.0,
        grants_glider: false,
        grants_bouncy_ragdoll: true,
    },
    GearSpec {
        kind: GearKind::MoonFlippers,
        slot: GearSlot::Paws,
        name: "Moon Flippers",
        short_key_label: "Flippers",
        tagline: "Slappy neon swim fins tuned for aquatic missiles.",
        ability_name: "Hydro Dash",
        ability_desc: "Blast a pressurized hydro-jet forward across land or water, scattering everything in your wake.",
        control_hint: "[V] Trigger Ability",
        passive_summary: "2.0x Swim Speed, +15% Move Speed",
        cooldown_secs: 2.6,
        active_duration_secs: 0.65,
        accent_rgb: [0.18, 0.78, 0.72],
        speed_mult: 1.15,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 2.00,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.0,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.0,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::LeafBlower,
        slot: GearSlot::Hand,
        name: "Leaf Blower",
        short_key_label: "Blower",
        tagline: "Two-stroke suburban menace turned pocket hurricane.",
        ability_name: "Gale Force",
        ability_desc: "Channel a sustained 2.5 s hurricane wind cone that scatters props and tumbles crowds.",
        control_hint: "[V] Trigger Ability",
        passive_summary: "+45% Prop Push Power",
        cooldown_secs: 4.5,
        active_duration_secs: 2.5,
        accent_rgb: [0.96, 0.48, 0.14],
        speed_mult: 1.0,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.0,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.45,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::TubaHorn,
        slot: GearSlot::Hand,
        name: "Tuba Horn",
        short_key_label: "Tuba",
        tagline: "One hundred decibels of polished brass indignity.",
        ability_name: "Honk Shockwave",
        ability_desc: "Unleash a thunderous 13 m low-brass cone blast that ragdolls crowds and boosts chaos.",
        control_hint: "[V] Trigger Ability",
        passive_summary: "+40% Dook Radius, +25% Chaos Score",
        cooldown_secs: 3.0,
        active_duration_secs: 0.45,
        accent_rgb: [0.94, 0.74, 0.24],
        speed_mult: 1.0,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.25,
        dook_radius_mult: 1.40,
        prop_push_mult: 1.0,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::GrapplePlunger,
        slot: GearSlot::Hand,
        name: "Grapple Plunger",
        short_key_label: "Plunger",
        tagline: "Tactical rubber suction cup on an 18-meter line.",
        ability_name: "Plunger Yoink",
        ability_desc: "Shoot an 18 m suction tether that yanks props and NPCs toward you—or zips you forward.",
        control_hint: "[V] Trigger Ability",
        passive_summary: "+25% Attack Impulse, +20% Prop Push",
        cooldown_secs: 2.4,
        active_duration_secs: 0.45,
        accent_rgb: [0.88, 0.24, 0.22],
        speed_mult: 1.0,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.25,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.0,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.20,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::ChronoGoggles,
        slot: GearSlot::Face,
        name: "Chrono Goggles",
        short_key_label: "Chrono",
        tagline: "Clockwork quartz lenses that stretch island seconds like taffy.",
        ability_name: "Bullet Time",
        ability_desc: "Slow vehicles, NPCs, props, gravity, and wind to 0.22x speed for 5.5 s while you move and smack at full 1.0x speed!",
        control_hint: "[V] Toggle Bullet Time (0.22x World)",
        passive_summary: "+15% Move Speed",
        cooldown_secs: 6.5,
        active_duration_secs: 5.5,
        accent_rgb: [0.22, 0.88, 0.96],
        speed_mult: 1.15,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.0,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.0,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::ChronoStopwatch,
        slot: GearSlot::Hand,
        name: "Chrono Stopwatch",
        short_key_label: "Stopwatch",
        tagline: "Pocket brass chronometer with an aggressively tempting pause button.",
        ability_name: "Time Freeze",
        ability_desc: "Freeze the whole world dead for up to 5.5 s; every bump, whack, or throw queues up and detonates ALL AT ONCE on resume!",
        control_hint: "[V] Freeze Time  •  Press [V] Again to Release",
        passive_summary: "+20% Chaos Score",
        cooldown_secs: 7.5,
        active_duration_secs: 5.5,
        accent_rgb: [0.76, 0.44, 0.98],
        speed_mult: 1.0,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.20,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.0,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::SplatienBlaster,
        slot: GearSlot::Hand,
        name: "Splatien Blaster",
        short_key_label: "Splatien",
        tagline: "Launches adorable neon-magenta sticky alien octopuses from orbit.",
        ability_name: "Splatien Launcher",
        ability_desc: "Rapid-fire up to 12 cute sticky alien octopuses onto props, NPCs & walls, wiggle cutely, then chain-detonate all on command!",
        control_hint: "[V] Shoot Sticky Splatien  •  [H] Detonate All",
        passive_summary: "+20% Chaos Score, +15% Attack Impulse",
        cooldown_secs: 0.35,
        active_duration_secs: 0.0,
        accent_rgb: [0.96, 0.28, 0.78],
        speed_mult: 1.0,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.15,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.20,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.0,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::FireworksPack,
        slot: GearSlot::Back,
        name: "Fireworks Pack",
        short_key_label: "Fireworks",
        tagline: "Five questionable backyard bottle-rockets bundled with festival twine.",
        ability_name: "Skyrocket Salvo",
        ability_desc: "Fire 5 wild spiraling bottle-rockets forward that streak erratically and burst in colorful multi-color chaos explosions!",
        control_hint: "[V] Trigger Ability",
        passive_summary: "+15% Move Speed, +20% Jump Velocity",
        cooldown_secs: 3.8,
        active_duration_secs: 0.0,
        accent_rgb: [1.0, 0.36, 0.24],
        speed_mult: 1.15,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.20,
        chaos_score_mult: 1.0,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.0,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::DiscoAfro,
        slot: GearSlot::Head,
        name: "Disco Afro",
        short_key_label: "Disco",
        tagline: "Maximum volume funky curls crowned by a spinning mirror ball.",
        ability_name: "Funky Fever",
        ability_desc: "Drop a 13 m rainbow disco groove for 4.0 s forcing nearby NPCs into boogie dancing and hopping props before a beat-drop pop!",
        control_hint: "[V] Trigger Ability",
        passive_summary: "+35% Dook Radius, +20% Chaos Score",
        cooldown_secs: 5.5,
        active_duration_secs: 4.0,
        accent_rgb: [0.98, 0.36, 0.92],
        speed_mult: 1.0,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.20,
        dook_radius_mult: 1.35,
        prop_push_mult: 1.0,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::BananaPeelBelt,
        slot: GearSlot::Back,
        name: "Banana Peel Belt",
        short_key_label: "Bananas",
        tagline: "Slapstick utility belt stocked with grade-A slippery peels.",
        ability_name: "Slip-n-Slide",
        ability_desc: "Drop 4 giant banana peels (up to 12 live) that send touching NPCs or props flying in a cartoon slip-spin, plus a forward hop!",
        control_hint: "[V] Trigger Ability",
        passive_summary: "+20% Move Speed, +25% Prop Push",
        cooldown_secs: 2.6,
        active_duration_secs: 0.0,
        accent_rgb: [0.99, 0.88, 0.14],
        speed_mult: 1.20,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.0,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.25,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::BowlingHelmet,
        slot: GearSlot::Head,
        name: "Bowling Helmet",
        short_key_label: "Bowling",
        tagline: "Polished sixteen-pound resin shell drilled with three finger holes.",
        ability_name: "Ferret Strike!",
        ability_desc: "Curl into a 1.8 s turbo bowling-ball roll plowing through props and crowds like pins with escalating Strike bonuses!",
        control_hint: "[V] Trigger Ability",
        passive_summary: "2.1x Prop Push Power, Bouncy Ragdoll",
        cooldown_secs: 4.2,
        active_duration_secs: 1.8,
        accent_rgb: [0.24, 0.54, 0.98],
        speed_mult: 1.0,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.0,
        dook_radius_mult: 1.0,
        prop_push_mult: 2.10,
        grants_glider: false,
        grants_bouncy_ragdoll: true,
    },
    GearSpec {
        kind: GearKind::GravityBoots,
        slot: GearSlot::Paws,
        name: "Gravity Boots",
        short_key_label: "GravBoots",
        tagline: "Lead-core seismic stompers humming with gravitational coils.",
        ability_name: "Stomp Quake",
        ability_desc: "Double-pulse 11 m seismic stomp: pulse 1 lifts every prop & NPC 4 m straight up, then 0.35 s later pulse 2 slams them outward!",
        control_hint: "[V] Trigger Ability",
        passive_summary: "1.35x Gravity, 1.6x Attack Impulse, +50% Prop Push",
        cooldown_secs: 4.0,
        active_duration_secs: 0.35,
        accent_rgb: [0.66, 0.42, 0.96],
        speed_mult: 1.0,
        gravity_mult: 1.35,
        attack_impulse_mult: 1.60,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.0,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.50,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::ShrinkRayGoggles,
        slot: GearSlot::Face,
        name: "Shrink Ray Goggles",
        short_key_label: "ShrinkRay",
        tagline: "Mad-scientist emerald optics calibrated to 'squeaky toy size'.",
        ability_name: "Shrinky Zapper",
        ability_desc: "Fire an 18 m neon-green shrink beam that miniaturizes hit props and NPCs to 0.40x squeaky toy size for 8.0 s!",
        control_hint: "[V] Trigger Ability",
        passive_summary: "+25% Chaos Score, +25% Dook Radius",
        cooldown_secs: 4.2,
        active_duration_secs: 0.55,
        accent_rgb: [0.24, 0.96, 0.38],
        speed_mult: 1.0,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.25,
        dook_radius_mult: 1.25,
        prop_push_mult: 1.0,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::TornadoTail,
        slot: GearSlot::Back,
        name: "Tornado Tail",
        short_key_label: "Tornado",
        tagline: "Miniature wind-tunnel rotor strapped directly over the tail.",
        ability_name: "Ferret Twister",
        ability_desc: "Spin inside an 11.5 m cyclone funnel for 3.5 s that lifts and whips props & NPCs in a rising spiral before flinging them sky-high!",
        control_hint: "[V] Trigger Ability",
        passive_summary: "+20% Move Speed, 0.78x Gravity",
        cooldown_secs: 6.0,
        active_duration_secs: 3.5,
        accent_rgb: [0.52, 0.88, 0.98],
        speed_mult: 1.20,
        gravity_mult: 0.78,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.0,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.0,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::FerretzillaHood,
        slot: GearSlot::Head,
        name: "Ferretzilla Hood",
        short_key_label: "Kaiju",
        tagline: "Pocket-sized menace, skyscraper-sized stomp.",
        ability_name: "Kaiju Growth Spurt",
        ability_desc: "Inflate to 3.2x giant Kaiju scale for 6.5 s with booming stomp shockwaves and a bass roar that scatters clutter!",
        control_hint: "[V] Grow 3.2x Giant + Stomp Roar",
        passive_summary: "+25% Prop Push, +20% Attack Impulse",
        cooldown_secs: 7.0,
        active_duration_secs: 6.5,
        accent_rgb: [0.22, 0.82, 0.34],
        speed_mult: 1.0,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.20,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.0,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.25,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::MimeBeret,
        slot: GearSlot::Head,
        name: "Mime Beret",
        short_key_label: "Mime",
        tagline: "Unlicensed street performance.",
        ability_name: "Invisible Mime Wall",
        ability_desc: "Pat down a shimmering solid glass barrier ahead (up to 3 live) that rebounds fleeing NPCs, props, and traffic!",
        control_hint: "[V] Place Solid Glass Wall (Up to 3)",
        passive_summary: "+15% Move Speed, Bouncy Ragdoll",
        cooldown_secs: 2.8,
        active_duration_secs: 0.0,
        accent_rgb: [0.86, 0.90, 0.96],
        speed_mult: 1.15,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.0,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.0,
        grants_glider: false,
        grants_bouncy_ragdoll: true,
    },
    GearSpec {
        kind: GearKind::PsiCraneVisor,
        slot: GearSlot::Face,
        name: "Psi-Crane Visor",
        short_key_label: "PsiCrane",
        tagline: "Mind over scattered street furniture.",
        ability_name: "Telekinetic Lift & Slam",
        ability_desc: "Lock a glowing magenta psi-beam onto targets ahead, hoist them mid-air for 3.5 s, then slam them down on [V] or expiry!",
        control_hint: "[V] Hoist Targets • [V] Again to Slam",
        passive_summary: "+20% Chaos Score, +20% Prop Push",
        cooldown_secs: 5.0,
        active_duration_secs: 3.5,
        accent_rgb: [0.92, 0.24, 0.88],
        speed_mult: 1.0,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.20,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.20,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::CryoBreathMask,
        slot: GearSlot::Face,
        name: "Cryo-Breath Mask",
        short_key_label: "CryoMask",
        tagline: "Instant NPC curling, zero chill.",
        ability_name: "Sub-Zero Frost Breath",
        ability_desc: "Exhale a sparkling sub-zero cone that encases nearby props and NPCs into slippery low-friction sliding ice cubes!",
        control_hint: "[V] Freeze Targets Into Sliding Ice",
        passive_summary: "+20% Dook Radius, +15% Move Speed",
        cooldown_secs: 4.0,
        active_duration_secs: 0.55,
        accent_rgb: [0.46, 0.92, 1.0],
        speed_mult: 1.15,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.0,
        dook_radius_mult: 1.20,
        prop_push_mult: 1.0,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::MassScramblerMonocle,
        slot: GearSlot::Face,
        name: "Mass-Scrambler Monocle",
        short_key_label: "MassFlip",
        tagline: "Heavy cars float; apples hit like anvils.",
        ability_name: "Physics Mass Flip",
        ability_desc: "Sweep a 14 m amber distortion wave for 7.0 s inverting prop mass and gravity so heavy clutter floats while tiny props smash like anvils!",
        control_hint: "[V] Invert Prop Mass & Gravity (14m)",
        passive_summary: "+25% Chaos Score, +25% Prop Push",
        cooldown_secs: 5.5,
        active_duration_secs: 7.0,
        accent_rgb: [0.98, 0.68, 0.16],
        speed_mult: 1.0,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.25,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.25,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::BubbleWandRing,
        slot: GearSlot::Face,
        name: "Bubble-Wand Ring",
        short_key_label: "Bubbles",
        tagline: "Pop goes the pedestrian.",
        ability_name: "Iridescent Bubble Lift",
        ability_desc: "Blow 3 wobbling iridescent soap bubbles that trap touching props and NPCs aloft for 4.5 s before a bouncy suds pop!",
        control_hint: "[V] Blow 3 Floating Trap Bubbles",
        passive_summary: "0.85x Gravity, +15% Jump Velocity",
        cooldown_secs: 3.4,
        active_duration_secs: 4.5,
        accent_rgb: [0.56, 0.88, 0.98],
        speed_mult: 1.0,
        gravity_mult: 0.85,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.15,
        chaos_score_mult: 1.0,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.0,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::RedDotSpecs,
        slot: GearSlot::Face,
        name: "Red-Dot Cat-Eye Specs",
        short_key_label: "RedDot",
        tagline: "Resistance is futile (especially for chickens).",
        ability_name: "Unstoppable Red Dot",
        ability_desc: "Shine a twitching crimson laser dot ahead for 4.5 s—every NPC and chicken within 16 m sprints into a rolling dogpile!",
        control_hint: "[V] Shine Laser Dot for Crowd Dogpile",
        passive_summary: "+30% Dook Radius, +15% Chaos Score",
        cooldown_secs: 4.5,
        active_duration_secs: 4.5,
        accent_rgb: [1.0, 0.16, 0.24],
        speed_mult: 1.0,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.15,
        dook_radius_mult: 1.30,
        prop_push_mult: 1.0,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::HoloHamsterPack,
        slot: GearSlot::Back,
        name: "Holo-Hamster Pack",
        short_key_label: "Hamster",
        tagline: "Inside every great ferret is a glowing pinball.",
        ability_name: "Plasma-Ball Ricochet",
        ability_desc: "Deploy a glowing neon energy hamster-ball around yourself for 4.5 s, rolling at 1.75x speed and pinballing props & crowds!",
        control_hint: "[V] Roll Inside Energy Hamster-Ball",
        passive_summary: "+15% Move Speed, Bouncy Ragdoll",
        cooldown_secs: 5.5,
        active_duration_secs: 4.5,
        accent_rgb: [0.18, 0.94, 0.88],
        speed_mult: 1.15,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.0,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.0,
        grants_glider: false,
        grants_bouncy_ragdoll: true,
    },
    GearSpec {
        kind: GearKind::WhoopeeCushionPack,
        slot: GearSlot::Back,
        name: "Giant Whoopee Cushion",
        short_key_label: "Whoopee",
        tagline: "Maximum pffft, minimum dignity.",
        ability_name: "Whoopee Rocket Blast",
        ability_desc: "Blast a thunderous cartoon fart-jet rocketing you forward while leaving a lime-green stink cloud that topples nearby NPCs!",
        control_hint: "[V] Cartoon Fart-Jet + Stink Panic",
        passive_summary: "+25% Jump Velocity, +20% Dook Radius",
        cooldown_secs: 3.2,
        active_duration_secs: 0.0,
        accent_rgb: [0.96, 0.42, 0.62],
        speed_mult: 1.0,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.25,
        chaos_score_mult: 1.0,
        dook_radius_mult: 1.20,
        prop_push_mult: 1.0,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::VendingMachinePack,
        slot: GearSlot::Back,
        name: "Vending Machine Pack",
        short_key_label: "Vending",
        tagline: "Exact change only (or else).",
        ability_name: "Exact-Change Sky-Drop",
        ability_desc: "Summon a rattling 180 kg mystery vending machine from the sky ahead, flattening clutter with a metallic crash!",
        control_hint: "[V] Drop 180 kg Vending Machine Ahead",
        passive_summary: "+35% Prop Push, +20% Chaos Score",
        cooldown_secs: 4.2,
        active_duration_secs: 0.0,
        accent_rgb: [0.88, 0.18, 0.24],
        speed_mult: 1.0,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.20,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.35,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::MachSneakers,
        slot: GearSlot::Paws,
        name: "Mach-Blur Sneakers",
        short_key_label: "MachBlur",
        tagline: "Outrun your own hat.",
        ability_name: "Supersonic Slipstream",
        ability_desc: "Rocket forward at 2.2x speedster velocity for 2.4 s, trailing a golden sonic vacuum wake that yanks props and crowds in your path!",
        control_hint: "[V] 2.2x Speedster Dash + Vacuum Wake",
        passive_summary: "1.35x Move Speed, +15% Jump Velocity",
        cooldown_secs: 4.2,
        active_duration_secs: 2.4,
        accent_rgb: [1.0, 0.80, 0.14],
        speed_mult: 1.35,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.15,
        chaos_score_mult: 1.0,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.0,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::TectonicGreaves,
        slot: GearSlot::Paws,
        name: "Tectonic Pillar Greaves",
        short_key_label: "Tectonic",
        tagline: "Pop-up rock ramps on demand.",
        ability_name: "Earth-Pillar Erupt",
        ability_desc: "Stomp a rune ahead to thrust a solid angled stone stunt-ramp pillar from the earth (up to 3 live), launching everything above skyward!",
        control_hint: "[V] Erupt Solid Stone Stunt Ramp (Up to 3)",
        passive_summary: "1.20x Attack Impulse, +35% Prop Push",
        cooldown_secs: 3.4,
        active_duration_secs: 0.0,
        accent_rgb: [0.76, 0.56, 0.34],
        speed_mult: 1.0,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.20,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.0,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.35,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::ClownShoes,
        slot: GearSlot::Paws,
        name: "Squeaky Clown Shoes",
        short_key_label: "Clown",
        tagline: "Honk softly and trip a big crowd.",
        ability_name: "Mega Honk-Kick",
        ability_desc: "Unleash a giant slapstick honk-punt shockwave that sends nearby props and crowds somersaulting head-over-heels!",
        control_hint: "[V] Slapstick Honk-Punt Somersault",
        passive_summary: "+25% Attack Impulse, Bouncy Ragdoll",
        cooldown_secs: 2.8,
        active_duration_secs: 0.45,
        accent_rgb: [0.98, 0.24, 0.20],
        speed_mult: 1.0,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.25,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.0,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.0,
        grants_glider: false,
        grants_bouncy_ragdoll: true,
    },
    GearSpec {
        kind: GearKind::SnapBrickSlippers,
        slot: GearSlot::Paws,
        name: "Snap-Brick Slippers",
        short_key_label: "Bricks",
        tagline: "Barefoot mayhem, bottled.",
        ability_name: "Midnight Brick Spill",
        ability_desc: "Scatter 8 colorful painful plastic bricks across the floor—any NPC stepping on them erupts into a frantic YOWCH! hop-topple!",
        control_hint: "[V] Scatter 8 Painful Toy Bricks",
        passive_summary: "+15% Move Speed, +20% Chaos Score",
        cooldown_secs: 3.0,
        active_duration_secs: 0.0,
        accent_rgb: [0.96, 0.72, 0.10],
        speed_mult: 1.15,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.20,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.0,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::RoombaPaws,
        slot: GearSlot::Paws,
        name: "Dual Roomba Paws",
        short_key_label: "Roomba",
        tagline: "Bump, pivot, repeat at 3 AM.",
        ability_name: "Autonomous Bump-Turbo",
        ability_desc: "Engage 3.8 s robot-vacuum auto-cruise at 1.65x speed—every bump punts obstacles sideways and ricochet-pivots you 110 degrees!",
        control_hint: "[V] Robot-Vacuum Auto-Cruise & Pivot",
        passive_summary: "1.25x Move Speed, +30% Prop Push",
        cooldown_secs: 4.8,
        active_duration_secs: 3.8,
        accent_rgb: [0.22, 0.74, 0.88],
        speed_mult: 1.25,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.0,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.30,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::ShoelaceSneakers,
        slot: GearSlot::Paws,
        name: "Shoelace-Bandit Sneakers",
        short_key_label: "Shoelace",
        tagline: "Double-knotted chaos.",
        ability_name: "Double-Knot Own-Laces",
        ability_desc: "Zip through nearby crowds tying every NPC's own shoelaces together for 5.0 s into a frantic bunny-hop potato-sack stampede!",
        control_hint: "[V] Tie Crowd Shoelaces Into Bunny-Hops",
        passive_summary: "1.20x Move Speed, +20% Chaos Score",
        cooldown_secs: 4.5,
        active_duration_secs: 5.0,
        accent_rgb: [0.32, 0.94, 0.44],
        speed_mult: 1.20,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.20,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.0,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::WormholeWand,
        slot: GearSlot::Hand,
        name: "Wormhole Portal Wand",
        short_key_label: "Wormhole",
        tagline: "Now you're thinking with ferrets.",
        ability_name: "Dual-Link Wormhole",
        ability_desc: "Alternate placing linked Orange and Teal wormhole hoops—ferrets, props, and NPCs entering one shoot out the other conserving velocity!",
        control_hint: "[V] Alternate Orange & Teal Portals",
        passive_summary: "+15% Move Speed, +15% Chaos Score",
        cooldown_secs: 1.2,
        active_duration_secs: 0.0,
        accent_rgb: [0.98, 0.52, 0.14],
        speed_mult: 1.15,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.15,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.0,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::MjolnirHammer,
        slot: GearSlot::Hand,
        name: "Mjolnir Plush-Hammer",
        short_key_label: "Mjolnir",
        tagline: "Worthy ferrets only; 10,000 kg for everyone else.",
        ability_name: "Unworthy Pin & Recall",
        ability_desc: "Hurl the runic plush-hammer to pin struck targets under 10,000 kg of cosmic weight; press [V] again to thunder-recall it through crowds!",
        control_hint: "[V] Hurl & Pin 10,000 kg • [V] Recall",
        passive_summary: "1.65x Attack Impulse, +35% Prop Push",
        cooldown_secs: 4.0,
        active_duration_secs: 0.0,
        accent_rgb: [0.42, 0.72, 1.0],
        speed_mult: 1.0,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.65,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.0,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.35,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::KatamariCone,
        slot: GearSlot::Hand,
        name: "Cotton-Candy Katamari",
        short_key_label: "Katamari",
        tagline: "Sweet, sticky, unstoppable snowball.",
        ability_name: "Sugar-Swirl Roll-Up",
        ability_desc: "Roll a giant sticky cotton-candy ball ahead of your paws for 5.0 s, gluing passing props and NPCs into a growing clump before a finale fling!",
        control_hint: "[V] Roll Sticky Ball Gluing Props & NPCs",
        passive_summary: "+25% Prop Push, +20% Chaos Score",
        cooldown_secs: 6.0,
        active_duration_secs: 5.0,
        accent_rgb: [0.98, 0.54, 0.82],
        speed_mult: 1.0,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.0,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.20,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.25,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
    GearSpec {
        kind: GearKind::CheckoutScanner,
        slot: GearSlot::Hand,
        name: "Self-Checkout Scanner",
        short_key_label: "Scanner",
        tagline: "UNEXPECTED ITEM IN BAGGING AREA!",
        ability_name: "Unexpected Item Eject",
        ability_desc: "Sweep a rapid-beep crimson barcode laser for 2.2 s, scanning up to 4 targets and catapulting them skyward like unexpected items!",
        control_hint: "[V] Rapid-Beep & Sky-Eject 4 Targets",
        passive_summary: "+20% Attack Impulse, +25% Chaos Score",
        cooldown_secs: 4.6,
        active_duration_secs: 2.2,
        accent_rgb: [0.96, 0.22, 0.26],
        speed_mult: 1.0,
        gravity_mult: 1.0,
        attack_impulse_mult: 1.20,
        swim_mult: 1.0,
        jump_vel_mult: 1.0,
        chaos_score_mult: 1.25,
        dook_radius_mult: 1.0,
        prop_push_mult: 1.0,
        grants_glider: false,
        grants_bouncy_ragdoll: false,
    },
];

const fn build_full_catalog() -> [GearSpec; GearKind::COUNT] {
    let mut out = [GEAR_CATALOG_BASE[0]; GearKind::COUNT];
    let mut i = 0;
    while i < BASE_GEAR_COUNT {
        out[i] = GEAR_CATALOG_BASE[i];
        i += 1;
    }
    let mut j = 0;
    while j < PACK3_GEAR_COUNT {
        out[BASE_GEAR_COUNT + j] = GEAR_CATALOG_PACK3[j];
        j += 1;
    }
    let mut k = 0;
    while k < PACK4_GEAR_COUNT {
        out[BASE_GEAR_COUNT + PACK3_GEAR_COUNT + k] = GEAR_CATALOG_PACK4[k];
        k += 1;
    }
    out
}

/// Authoritative catalog table indexed directly by `GearKind as usize` (`0..150`).
pub const GEAR_CATALOG: [GearSpec; GearKind::COUNT] = build_full_catalog();

impl GearKind {
    /// Total number of wearables in the canonical catalog.
    pub const COUNT: usize = BASE_GEAR_COUNT + PACK3_GEAR_COUNT + PACK4_GEAR_COUNT;

    /// Canonical ordered list of all 150 wearables (`ALL[k as usize] == k`).
    pub const ALL: [GearKind; Self::COUNT] = [
        Self::RedSoloCup,
        Self::YellowRollerSkates,
        Self::GoldenLadle,
        Self::HardHat,
        Self::SpaceHelmet,
        Self::SodaJetpack,
        Self::CaptainHat,
        Self::WizardHat,
        Self::CrownOfChaos,
        Self::LaserVisor,
        Self::GooglyGlasses,
        Self::SnorkelMask,
        Self::RubberDuckFloatie,
        Self::MagnetPack,
        Self::GliderWings,
        Self::SpringBoots,
        Self::MoonFlippers,
        Self::LeafBlower,
        Self::TubaHorn,
        Self::GrapplePlunger,
        Self::ChronoGoggles,
        Self::ChronoStopwatch,
        Self::SplatienBlaster,
        Self::FireworksPack,
        Self::DiscoAfro,
        Self::BananaPeelBelt,
        Self::BowlingHelmet,
        Self::GravityBoots,
        Self::ShrinkRayGoggles,
        Self::TornadoTail,
        Self::FerretzillaHood,
        Self::MimeBeret,
        Self::PsiCraneVisor,
        Self::CryoBreathMask,
        Self::MassScramblerMonocle,
        Self::BubbleWandRing,
        Self::RedDotSpecs,
        Self::HoloHamsterPack,
        Self::WhoopeeCushionPack,
        Self::VendingMachinePack,
        Self::MachSneakers,
        Self::TectonicGreaves,
        Self::ClownShoes,
        Self::SnapBrickSlippers,
        Self::RoombaPaws,
        Self::ShoelaceSneakers,
        Self::WormholeWand,
        Self::MjolnirHammer,
        Self::KatamariCone,
        Self::CheckoutScanner,
        Self::NanoNoodleHelmet,
        Self::ShadowDookHeadband,
        Self::TeslaStaticHelmet,
        Self::RoosterCrown,
        Self::PinataSombrero,
        Self::ConductorCap,
        Self::BeehiveWig,
        Self::WifiRouterCrown,
        Self::TinfoilHat,
        Self::TrafficWardenCap,
        Self::QuantumSwapShades,
        Self::PhaseShiftVisor,
        Self::WatermelonSmile,
        Self::PartyKazooMask,
        Self::FrogTongueSnout,
        Self::SpaghettiMustache,
        Self::BedsheetGhostMask,
        Self::SnoozeSleepMask,
        Self::RingLightShades,
        Self::HoaReadingGlasses,
        Self::RecallLoopThruster,
        Self::ElasticNoodleRig,
        Self::JumpPadDispenser,
        Self::PocketVoidPack,
        Self::PopcornKettlePack,
        Self::TubeManPack,
        Self::BubbleWrapCape,
        Self::EspressoIvPack,
        Self::SockThiefCape,
        Self::VelvetRopeBelt,
        Self::MagClingWalkers,
        Self::HorizonFlipperPaws,
        Self::ZeroFrictionBooties,
        Self::HardLightPaws,
        Self::SharkChompSlippers,
        Self::JackInBoxClogs,
        Self::WaffleIronStompers,
        Self::DadSocksSandals,
        Self::WetCementBoots,
        Self::DiggingPaws,
        Self::BoomerangDisc,
        Self::HyperWinchCoupler,
        Self::HeliumBalloonBunch,
        Self::CustardPiePlatter,
        Self::RubberChicken,
        Self::GiantFoamFinger,
        Self::DadBbqTongs,
        Self::KaraokeMic,
        Self::TaxAuditBriefcase,
        Self::EndlessReceipt,
        Self::PinballBumperCrown,
        Self::StormcloudBeanie,
        Self::DominoTopHat,
        Self::JugglerJesterCap,
        Self::CuckooClockHelm,
        Self::MoleMinerHelmet,
        Self::OrbitalDishBeanie,
        Self::PuppeteerBeret,
        Self::ChopperBeanie,
        Self::VolcanoTikiCrown,
        Self::KaleidoscopeGoggles,
        Self::XRayBlueprintSpecs,
        Self::AuctioneerMonocle,
        Self::PeriscopeVisor,
        Self::Cinema3DGlasses,
        Self::ArcWelderMask,
        Self::OperaSniperGlasses,
        Self::SudsFoamBeard,
        Self::HypnoParadeSpecs,
        Self::ThermalLockNvgs,
        Self::SeesawPlankPack,
        Self::ConveyorBeltPack,
        Self::ChromeToasterPack,
        Self::StuntKitePack,
        Self::ZiplineSpoolPack,
        Self::PaintballSentryPack,
        Self::StuntRampPack,
        Self::BouncyCastlePack,
        Self::HotPotatoBombPack,
        Self::RailCannonPack,
        Self::IceRinkBlades,
        Self::SuctionOctoPaws,
        Self::QuicksandSandals,
        Self::VelcroStackSocks,
        Self::MeteorCraterBoots,
        Self::TapDanceOxfords,
        Self::CoasterLoopSkates,
        Self::CircusStiltPaws,
        Self::PinballFlipperShoes,
        Self::BubbleElevatorBoots,
        Self::AnglerFishingRod,
        Self::WreckingBallCrane,
        Self::CometYoYo,
        Self::AlpineCheeseWheel,
        Self::BoxingGloveTrap,
        Self::MaestroBaton,
        Self::PartyDroneRemote,
        Self::CartoonPaintRoller,
        Self::TitanSlingshot,
        Self::ChaosSnowglobe,
    ];

    /// Convert a raw catalog index (`0..150`) into a [`GearKind`], if in bounds.
    pub const fn from_index(idx: usize) -> Option<Self> {
        if idx < Self::COUNT {
            Some(Self::ALL[idx])
        } else {
            None
        }
    }

    /// Borrow the static [`GearSpec`] entry for this wearable.
    pub const fn spec(self) -> &'static GearSpec {
        &GEAR_CATALOG[self as usize]
    }

    /// Human-readable display name.
    pub const fn name(self) -> &'static str {
        self.spec().name
    }

    /// Compact HUD/hotkey label (original 7 keep `"1:Cup"`..`"7:Captain"`).
    pub const fn short_key_label(self) -> &'static str {
        self.spec().short_key_label
    }

    /// Equipment slot this wearable occupies.
    pub const fn slot(self) -> GearSlot {
        self.spec().slot
    }

    /// Primary UI accent swatch color in linear/sRGB `0.0..=1.0` range.
    pub const fn accent_rgb(self) -> [f32; 3] {
        self.spec().accent_rgb
    }

    /// Static slice of every wearable belonging to `slot`.
    pub const fn all_in_slot(slot: GearSlot) -> &'static [GearKind] {
        match slot {
            GearSlot::Head => &HEAD_SLOT_ITEMS,
            GearSlot::Face => &FACE_SLOT_ITEMS,
            GearSlot::Back => &BACK_SLOT_ITEMS,
            GearSlot::Paws => &PAWS_SLOT_ITEMS,
            GearSlot::Hand => &HAND_SLOT_ITEMS,
        }
    }
}

/// Player's live wearable unlock state, slot-exclusive equipment state (up to 5 slots),
/// and currently bound `[V]` active ability wearable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GearLoadout {
    pub unlocked: [bool; GearKind::COUNT],
    pub equipped: [bool; GearKind::COUNT],
    active_ability: Option<GearKind>,
}

impl Default for GearLoadout {
    fn default() -> Self {
        Self::new()
    }
}

impl GearLoadout {
    /// Construct the sandbox starter loadout: all 150 wearables unlocked, starter kit equipped
    /// (`RedSoloCup`, `YellowRollerSkates`, `GoldenLadle`), active ability bound to `RedSoloCup`.
    pub fn new() -> Self {
        let mut loadout = Self {
            unlocked: [true; GearKind::COUNT],
            equipped: [false; GearKind::COUNT],
            active_ability: None,
        };
        loadout.equip_starter_kit();
        loadout
    }

    /// Returns `true` if `kind` is unlocked in the wardrobe.
    pub fn is_unlocked(&self, kind: GearKind) -> bool {
        self.unlocked[kind as usize]
    }

    /// Returns `true` if `kind` is currently worn on the ferret.
    pub fn is_equipped(&self, kind: GearKind) -> bool {
        self.equipped[kind as usize]
    }

    /// Equip `kind`, automatically unequipping any other wearable in the same [`GearSlot`].
    ///
    /// Newly equipped wearables become the active `[V]` ability immediately so players can test
    /// them right away; returns `false` only if `kind` is locked.
    pub fn equip(&mut self, kind: GearKind) -> bool {
        if !self.unlocked[kind as usize] {
            return false;
        }
        let target_slot = kind.slot();
        for &other in GearKind::all_in_slot(target_slot) {
            self.equipped[other as usize] = false;
        }
        self.equipped[kind as usize] = true;
        self.active_ability = Some(kind);
        true
    }

    /// Unequip `kind` if currently worn. If it was bound to `[V]`, falls back to the first
    /// remaining equipped wearable in slot order (or `None` if nothing remains equipped).
    pub fn unequip(&mut self, kind: GearKind) -> bool {
        if !self.equipped[kind as usize] {
            return false;
        }
        self.equipped[kind as usize] = false;
        if self.active_ability == Some(kind) {
            self.active_ability = self.first_equipped_in_slot_order();
        }
        true
    }

    /// Toggle `kind` on or off while enforcing slot exclusivity across all 5 slots.
    pub fn toggle(&mut self, kind: GearKind) -> bool {
        if !self.unlocked[kind as usize] {
            return false;
        }
        if self.equipped[kind as usize] {
            self.unequip(kind)
        } else {
            self.equip(kind)
        }
    }

    /// Unequip all wearables across all 5 slots and clear the active `[V]` ability.
    pub fn unequip_all(&mut self) {
        self.equipped = [false; GearKind::COUNT];
        self.active_ability = None;
    }

    /// Restore the iconic 3-piece starter kit (`RedSoloCup`, `YellowRollerSkates`, `GoldenLadle`)
    /// with `RedSoloCup` bound as the active `[V]` ability.
    pub fn equip_starter_kit(&mut self) {
        self.unequip_all();
        self.equip(GearKind::YellowRollerSkates);
        self.equip(GearKind::GoldenLadle);
        self.equip(GearKind::RedSoloCup);
    }

    /// Return the wearable currently equipped in `slot`, if any.
    pub fn equipped_in_slot(&self, slot: GearSlot) -> Option<GearKind> {
        GearKind::all_in_slot(slot)
            .iter()
            .copied()
            .find(|&kind| self.equipped[kind as usize])
    }

    /// Count how many of the 5 equipment slots currently hold a wearable (`0..=5`).
    pub fn equipped_count(&self) -> usize {
        self.equipped.iter().filter(|&&on| on).count()
    }

    /// Canonical zero-allocation 192-bit bitmask of equipped wearables across all 150 items.
    pub fn equipped_mask(&self) -> GearMask {
        let mut mask = GearMask::EMPTY;
        for kind in GearKind::ALL {
            if self.equipped[kind as usize] {
                mask.set(kind);
            }
        }
        mask
    }

    /// Restores equipped wearables from a persisted 192-bit mask and optional active ability index.
    pub fn restore_from_mask(&mut self, words: [u64; 3], active_ability_index: Option<u16>) {
        let mask = GearMask::from_words(words);
        self.unequip_all();
        for kind in GearKind::ALL {
            if mask.contains(kind) && self.unlocked[kind as usize] {
                self.equip(kind);
            }
        }
        if let Some(idx) = active_ability_index
            && let Some(&kind) = GearKind::ALL.get(idx as usize)
            && self.equipped[kind as usize]
        {
            self.active_ability = Some(kind);
        }
    }

    /// Return the currently equipped wearable bound to the active `[V]` ability key, if any.
    pub fn active_ability_gear(&self) -> Option<GearKind> {
        if let Some(kind) = self.active_ability
            && self.equipped[kind as usize]
        {
            return Some(kind);
        }
        self.first_equipped_in_slot_order()
    }

    /// Bind an already-equipped wearable as the active `[V]` ability; returns `false` if unequipped.
    pub fn set_active_ability(&mut self, kind: GearKind) -> bool {
        if !self.equipped[kind as usize] {
            return false;
        }
        self.active_ability = Some(kind);
        true
    }

    /// Advance the active `[V]` ability binding to the next equipped wearable in slot order.
    pub fn cycle_active_ability(&mut self) -> Option<GearKind> {
        let mut equipped_slots = [None; GearSlot::COUNT];
        let mut len = 0_usize;
        for slot in GearSlot::ALL {
            if let Some(k) = self.equipped_in_slot(slot) {
                equipped_slots[len] = Some(k);
                len += 1;
            }
        }
        if len == 0 {
            self.active_ability = None;
            return None;
        }
        let current = self.active_ability_gear();
        let next_idx =
            match current.and_then(|c| equipped_slots[..len].iter().position(|&x| x == Some(c))) {
                Some(pos) => (pos + 1) % len,
                None => 0,
            };
        let next = equipped_slots[next_idx];
        self.active_ability = next;
        next
    }

    /// Combined ground locomotion speed multiplier across equipped wearables.
    pub fn speed_mult(&self) -> f32 {
        self.fold_mult(|s| s.speed_mult, SPEED_MULT_MIN, SPEED_MULT_MAX)
    }

    /// Combined gravity scale across equipped wearables (`< 1.0` is floatier).
    pub fn gravity_mult(&self) -> f32 {
        self.fold_mult(|s| s.gravity_mult, GRAVITY_MULT_MIN, GRAVITY_MULT_MAX)
    }

    /// Combined melee & attack impulse multiplier across equipped wearables.
    pub fn attack_impulse_mult(&self) -> f32 {
        self.fold_mult(
            |s| s.attack_impulse_mult,
            ATTACK_IMPULSE_MULT_MIN,
            ATTACK_IMPULSE_MULT_MAX,
        )
    }

    /// Combined swim speed multiplier across equipped wearables.
    pub fn swim_mult(&self) -> f32 {
        self.fold_mult(|s| s.swim_mult, SWIM_MULT_MIN, SWIM_MULT_MAX)
    }

    /// Combined jump launch velocity multiplier across equipped wearables.
    pub fn jump_vel_mult(&self) -> f32 {
        self.fold_mult(|s| s.jump_vel_mult, JUMP_VEL_MULT_MIN, JUMP_VEL_MULT_MAX)
    }

    /// Combined chaos score multiplier across equipped wearables.
    pub fn chaos_score_mult(&self) -> f32 {
        self.fold_mult(
            |s| s.chaos_score_mult,
            CHAOS_SCORE_MULT_MIN,
            CHAOS_SCORE_MULT_MAX,
        )
    }

    /// Combined Dook war-dance shockwave radius multiplier across equipped wearables.
    pub fn dook_radius_mult(&self) -> f32 {
        self.fold_mult(
            |s| s.dook_radius_mult,
            DOOK_RADIUS_MULT_MIN,
            DOOK_RADIUS_MULT_MAX,
        )
    }

    /// Combined passive body prop-push impulse multiplier across equipped wearables.
    pub fn prop_push_mult(&self) -> f32 {
        self.fold_mult(|s| s.prop_push_mult, PROP_PUSH_MULT_MIN, PROP_PUSH_MULT_MAX)
    }

    /// Returns `true` if any equipped wearable grants passive mid-air gliding (`GliderWings`).
    pub fn has_glider(&self) -> bool {
        GearKind::ALL
            .iter()
            .any(|&k| self.equipped[k as usize] && k.spec().grants_glider)
    }

    /// Returns `true` if any equipped wearable grants high-bounce ragdoll restitution.
    pub fn has_bouncy_ragdoll(&self) -> bool {
        GearKind::ALL
            .iter()
            .any(|&k| self.equipped[k as usize] && k.spec().grants_bouncy_ragdoll)
    }

    fn first_equipped_in_slot_order(&self) -> Option<GearKind> {
        GearSlot::ALL
            .iter()
            .find_map(|&slot| self.equipped_in_slot(slot))
    }

    fn fold_mult(&self, f: fn(&GearSpec) -> f32, min_val: f32, max_val: f32) -> f32 {
        let mut prod = 1.0_f32;
        for kind in GearKind::ALL {
            if self.equipped[kind as usize] {
                prod *= f(kind.spec());
            }
        }
        prod.clamp(min_val, max_val)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_has_150_unique_well_formed_specs_and_preserves_original_indices() {
        assert_eq!(GearKind::COUNT, 150);
        assert_eq!(GearKind::ALL.len(), 150);
        assert_eq!(GEAR_CATALOG.len(), 150);

        // Original 7 discriminants must stay pinned at 0..7 and indices 0..100 untouched.
        assert_eq!(GearKind::RedSoloCup as usize, 0);
        assert_eq!(GearKind::YellowRollerSkates as usize, 1);
        assert_eq!(GearKind::GoldenLadle as usize, 2);
        assert_eq!(GearKind::HardHat as usize, 3);
        assert_eq!(GearKind::SpaceHelmet as usize, 4);
        assert_eq!(GearKind::SodaJetpack as usize, 5);
        assert_eq!(GearKind::CaptainHat as usize, 6);
        assert_eq!(GearKind::GrapplePlunger as usize, 19);
        assert_eq!(GearKind::ChronoGoggles as usize, 20);
        assert_eq!(GearKind::ChronoStopwatch as usize, 21);
        assert_eq!(GearKind::SplatienBlaster as usize, 22);
        assert_eq!(GearKind::TornadoTail as usize, 29);
        // Pack 2 indices 30..50 pinned strictly.
        assert_eq!(GearKind::FerretzillaHood as usize, 30);
        assert_eq!(GearKind::CheckoutScanner as usize, 49);
        // Pack 3 slot boundaries 50..100 pinned strictly.
        assert_eq!(GearKind::NanoNoodleHelmet as usize, 50);
        assert_eq!(GearKind::TrafficWardenCap as usize, 59);
        assert_eq!(GearKind::QuantumSwapShades as usize, 60);
        assert_eq!(GearKind::HoaReadingGlasses as usize, 69);
        assert_eq!(GearKind::RecallLoopThruster as usize, 70);
        assert_eq!(GearKind::VelvetRopeBelt as usize, 79);
        assert_eq!(GearKind::MagClingWalkers as usize, 80);
        assert_eq!(GearKind::DiggingPaws as usize, 89);
        assert_eq!(GearKind::BoomerangDisc as usize, 90);
        assert_eq!(GearKind::EndlessReceipt as usize, 99);
        // Pack 4 slot boundaries 100..150 pinned strictly.
        assert_eq!(GearKind::PinballBumperCrown as usize, 100);
        assert_eq!(GearKind::VolcanoTikiCrown as usize, 109);
        assert_eq!(GearKind::KaleidoscopeGoggles as usize, 110);
        assert_eq!(GearKind::ThermalLockNvgs as usize, 119);
        assert_eq!(GearKind::SeesawPlankPack as usize, 120);
        assert_eq!(GearKind::RailCannonPack as usize, 129);
        assert_eq!(GearKind::IceRinkBlades as usize, 130);
        assert_eq!(GearKind::BubbleElevatorBoots as usize, 139);
        assert_eq!(GearKind::AnglerFishingRod as usize, 140);
        assert_eq!(GearKind::ChaosSnowglobe as usize, 149);

        // Balanced exact 30 wearables per slot across all 5 slots.
        for slot in GearSlot::ALL {
            assert_eq!(
                GearKind::all_in_slot(slot).len(),
                30,
                "slot {slot:?} must contain exactly 30 wearables"
            );
        }

        let mut total_in_slots = 0_usize;
        let mut seen_in_slots = [false; GearKind::COUNT];
        for slot in GearSlot::ALL {
            let items = GearKind::all_in_slot(slot);
            for &k in items {
                assert_eq!(k.slot(), slot);
                assert!(!seen_in_slots[k as usize], "duplicate slot entry for {k:?}");
                seen_in_slots[k as usize] = true;
            }
            total_in_slots += items.len();
        }
        assert_eq!(total_in_slots, GearKind::COUNT);
        assert!(seen_in_slots.iter().all(|&s| s));

        let mut names = std::collections::HashSet::with_capacity(GearKind::COUNT);
        let mut labels = std::collections::HashSet::with_capacity(GearKind::COUNT);
        for (i, &kind) in GearKind::ALL.iter().enumerate() {
            assert_eq!(kind as usize, i);
            assert_eq!(GearKind::from_index(i), Some(kind));
            let spec = kind.spec();
            assert_eq!(spec.kind, kind);
            assert!(!spec.name.is_empty());
            assert!(
                spec.name.len() <= 26,
                "wearable card title too wide for 2-column Wardrobe pill (>26 chars): {} ({})",
                spec.name,
                spec.name.len()
            );
            assert!(names.insert(spec.name), "duplicate name: {}", spec.name);
            assert!(!spec.short_key_label.is_empty());
            assert!(
                labels.insert(spec.short_key_label),
                "duplicate short_key_label: {}",
                spec.short_key_label
            );
            assert!(!spec.tagline.is_empty());
            assert!(!spec.ability_name.is_empty());
            assert!(!spec.ability_desc.is_empty());
            assert!(!spec.control_hint.is_empty());
            assert!(!spec.passive_summary.is_empty());
            assert!(spec.cooldown_secs > 0.0 && spec.cooldown_secs.is_finite());
            assert!(spec.active_duration_secs >= 0.0 && spec.active_duration_secs.is_finite());
            for c in spec.accent_rgb {
                assert!((0.0..=1.0).contains(&c));
            }
        }
        assert_eq!(GearKind::from_index(150), None);
    }

    #[test]
    fn gear_mask_tracks_all_192_bits_across_three_u64_words_safely() {
        let mut mask = GearMask::EMPTY;
        assert!(mask.is_empty());
        assert_eq!(mask.count_ones(), 0);
        assert_eq!(mask.words(), [0, 0, 0]);
        assert_eq!(mask.lo(), 0);
        assert_eq!(mask.mid(), 0);
        assert_eq!(mask.hi(), 0);

        // Word boundaries: 0, 63 (lo), 64, 127 (mid), 128, 149 (hi).
        let probes = [
            GearKind::RedSoloCup,        // 0   -> lo bit 0
            GearKind::PartyKazooMask,    // 63  -> lo bit 63
            GearKind::FrogTongueSnout,   // 64  -> mid bit 0
            GearKind::BouncyCastlePack,  // 127 -> mid bit 63
            GearKind::HotPotatoBombPack, // 128 -> hi bit 0
            GearKind::ChaosSnowglobe,    // 149 -> hi bit 21
        ];
        for kind in probes {
            mask.set(kind);
            assert!(mask.contains(kind));
            assert!(mask.has_bit(kind as usize));
        }
        assert!(!mask.is_empty());
        assert_eq!(mask.count_ones(), probes.len() as u32);
        assert_eq!(mask.lo(), (1_u64 << 0) | (1_u64 << 63));
        assert_eq!(mask.mid(), (1_u64 << 0) | (1_u64 << 63));
        assert_eq!(mask.hi(), (1_u64 << 0) | (1_u64 << (149 - 128)));
        assert_eq!(GearMask::from_words(mask.words()), mask);

        // Out-of-bounds indices (>= 192) must never panic or corrupt words.
        let before = mask;
        mask.set_bit(192);
        mask.set_bit(999);
        assert_eq!(mask, before);
        assert!(!mask.has_bit(192));
        assert!(!mask.has_bit(999));
    }

    #[test]
    fn starter_loadout_and_slot_exclusivity_work_across_all_5_slots() {
        let mut loadout = GearLoadout::new();
        assert_eq!(loadout.equipped_count(), 3);
        assert!(loadout.is_equipped(GearKind::RedSoloCup));
        assert!(loadout.is_equipped(GearKind::YellowRollerSkates));
        assert!(loadout.is_equipped(GearKind::GoldenLadle));
        assert_eq!(loadout.active_ability_gear(), Some(GearKind::RedSoloCup));
        assert!((loadout.speed_mult() - 1.65).abs() < 1e-4);
        assert!((loadout.attack_impulse_mult() - 1.55).abs() < 1e-4);

        // Equip 1 item in each remaining slot -> 5 simultaneous slots filled.
        assert!(loadout.equip(GearKind::LaserVisor));
        assert!(loadout.equip(GearKind::GliderWings));
        assert_eq!(loadout.equipped_count(), 5);
        assert!(loadout.has_glider());
        assert_eq!(loadout.active_ability_gear(), Some(GearKind::GliderWings));

        // Equipping a different item in Paws replaces Roller Skates exclusively.
        assert!(loadout.equip(GearKind::SpringBoots));
        assert_eq!(loadout.equipped_count(), 5);
        assert!(!loadout.is_equipped(GearKind::YellowRollerSkates));
        assert!(loadout.is_equipped(GearKind::SpringBoots));
        assert!(loadout.has_bouncy_ragdoll());
        assert_eq!(
            loadout.equipped_in_slot(GearSlot::Paws),
            Some(GearKind::SpringBoots)
        );

        // Mask bits match equipped items exactly (192-bit GearMask across all 150 wearables).
        let mask = loadout.equipped_mask();
        assert_eq!(mask.count_ones(), 5);
        assert!(mask.contains(GearKind::SpringBoots));
        assert!(!mask.contains(GearKind::YellowRollerSkates));

        // Active ability cycling walks through all 5 equipped slots and wraps cleanly.
        assert!(loadout.set_active_ability(GearKind::RedSoloCup));
        assert!(!loadout.set_active_ability(GearKind::TubaHorn));
        let mut seen = Vec::new();
        for _ in 0..5 {
            seen.push(loadout.cycle_active_ability().expect("active ability"));
        }
        assert_eq!(seen.last().copied(), Some(GearKind::RedSoloCup));
        assert_eq!(seen.len(), 5);

        // Unequip all clears everything cleanly.
        loadout.unequip_all();
        assert_eq!(loadout.equipped_count(), 0);
        assert_eq!(loadout.equipped_mask(), GearMask::EMPTY);
        assert!(loadout.equipped_mask().is_empty());
        assert_eq!(loadout.active_ability_gear(), None);
        assert!((loadout.speed_mult() - 1.0).abs() < 1e-4);
        assert!((loadout.gravity_mult() - 1.0).abs() < 1e-4);
        assert!(!loadout.has_glider());
        assert!(!loadout.has_bouncy_ragdoll());

        // Restore starter kit.
        loadout.equip_starter_kit();
        assert_eq!(loadout.equipped_count(), 3);
        assert_eq!(loadout.active_ability_gear(), Some(GearKind::RedSoloCup));
    }

    #[test]
    fn stat_multipliers_match_legacy_expectations_and_stay_clamped() {
        let mut loadout = GearLoadout::new();
        loadout.unequip_all();
        loadout.equip(GearKind::HardHat);
        loadout.equip(GearKind::GoldenLadle);
        assert!((loadout.attack_impulse_mult() - (1.85 * 1.55)).abs() < 1e-4);

        loadout.unequip_all();
        loadout.equip(GearKind::SpaceHelmet);
        assert!((loadout.gravity_mult() - 0.46).abs() < 1e-4);

        loadout.equip(GearKind::GliderWings);
        assert!((loadout.gravity_mult() - (0.46 * 0.75)).abs() < 1e-4);

        loadout.unequip_all();
        loadout.equip(GearKind::CaptainHat);
        assert!((loadout.swim_mult() - 1.80).abs() < 1e-4);

        loadout.equip(GearKind::SnorkelMask);
        loadout.equip(GearKind::MoonFlippers);
        assert!(loadout.swim_mult() <= SWIM_MULT_MAX + 1e-4);

        // Verify Pack 1, Pack 2, Pack 3 & Pack 4 passives + high GearMask bits (`100..150`).
        loadout.unequip_all();
        loadout.equip(GearKind::BowlingHelmet);
        loadout.equip(GearKind::GravityBoots);
        loadout.equip(GearKind::TornadoTail);
        loadout.equip(GearKind::ChronoGoggles);
        loadout.equip(GearKind::SplatienBlaster);
        assert_eq!(loadout.equipped_count(), 5);
        assert!(loadout.has_bouncy_ragdoll());
        assert!(loadout.equipped_mask().contains(GearKind::TornadoTail));
        assert!((loadout.gravity_mult() - (1.35 * 0.78)).abs() < 1e-4);
        assert!(loadout.prop_push_mult() <= PROP_PUSH_MULT_MAX + 1e-4);

        // Equip highest-index Pack 4 items across all 5 slots (including bits >= 128 -> bit 149!).
        loadout.unequip_all();
        loadout.equip(GearKind::PinballBumperCrown); // bit 100 (mid word)
        loadout.equip(GearKind::ThermalLockNvgs); // bit 119 (mid word)
        loadout.equip(GearKind::StuntKitePack); // bit 123 (mid word, grants glider)
        loadout.equip(GearKind::IceRinkBlades); // bit 130 (hi word!)
        loadout.equip(GearKind::ChaosSnowglobe); // bit 149 (hi word!)
        let high_mask = loadout.equipped_mask();
        assert_eq!(high_mask.count_ones(), 5);
        assert!(high_mask.has_bit(100));
        assert!(high_mask.has_bit(119));
        assert!(high_mask.has_bit(123));
        assert!(high_mask.has_bit(130));
        assert!(high_mask.has_bit(149));
        assert_eq!(high_mask.lo(), 0);
        assert_ne!(high_mask.mid(), 0);
        assert_ne!(high_mask.hi(), 0);
        assert!(loadout.has_glider());
        assert!(loadout.has_bouncy_ragdoll());
        assert!((loadout.speed_mult() - (1.15 * 1.45)).abs() < 1e-4);
        assert!((loadout.gravity_mult() - (0.82 * 0.86)).abs() < 1e-4);
        assert!(loadout.chaos_score_mult() <= CHAOS_SCORE_MULT_MAX + 1e-4);
    }
}
