//! Procedural 16-bit mono PCM synthesizer and pooled Godot audio bank for cartoon chaos SFX.

use godot::builtin::PackedByteArray;
use godot::classes::audio_stream_wav::Format as WavFormat;
use godot::classes::{AudioServer, AudioStreamPlayer, AudioStreamWav, Node};
use godot::prelude::*;

pub const SAMPLE_RATE: u32 = 22_050;

const PCM_CLAMP_LIMIT: f32 = 0.98;
const PRNG_SEED_BASE: u32 = 0x9E37_79B9;
const PRNG_KIND_MIX: u32 = 0x85EB_CA6B;
const PRNG_LCG_MUL: u32 = 1_664_525;
const PRNG_LCG_INC: u32 = 1_013_904_223;

type SynthSpec = (f32, Box<dyn FnMut(f32, f32) -> f32>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum SfxKind {
    Dook = 0,
    Jump = 1,
    LadleClang = 2,
    WoodCrash = 3,
    GlassShatter = 4,
    Splash = 5,
    CannonBoom = 6,
    NpcYelp = 7,
    ChickenCluck = 8,
    HoardChime = 9,
    LandmarkFanfare = 10,
    TrainHorn = 11,
    ActivityChime = 12,
    RaceGate = 13,
    LaserZap = 14,
    MagicChime = 15,
    WindWhoosh = 16,
    TubaHonk = 17,
    BoingSpring = 18,
    MagnetHum = 19,
    PlungerPop = 20,
    TimeSlowDown = 21,
    TimeStopTick = 22,
    TimeResumeBoom = 23,
    SplatienSplat = 24,
    SplatienPop = 25,
    FireworkWhistle = 26,
    DiscoGroove = 27,
    SlipWhistle = 28,
    BowlingStrike = 29,
    ShrinkZap = 30,
    KaijuRoar = 31,
    MimeGlassBonk = 32,
    PsiHum = 33,
    CryoFreeze = 34,
    BubblePop = 35,
    WhoopeeFart = 36,
    VendingCrash = 37,
    ClownHonk = 38,
    BrickYowch = 39,
    PortalWhoosh = 40,
    ThunderRecall = 41,
    ScannerBeep = 42,
    SecretDiscovery = 43,
    RelicPickup = 44,
    WaterDive = 45,
    WaterBreach = 46,
    WaterBubble = 47,
    SwimStroke = 48,
    ElectricZap = 49,
    ChickenStampede = 50,
    PinataBurst = 51,
    TrainWhistle = 52,
    BeeBuzz = 53,
    UfoBeam = 54,
    PieSplat = 55,
    RubberSquawk = 56,
    AirhornCheer = 57,
    TongClack = 58,
    KaraokeSinging = 59,
    ReceiptWhip = 60,
    BalloonSqueak = 61,
    BubbleWrapPop = 62,
    PinballDing = 63,
    DominoClack = 64,
    CuckooChime = 65,
    MoleDig = 66,
    OrbitalIon = 67,
    HeliRotor = 68,
    VolcanoMortar = 69,
    AuctionGavel = 70,
    TorpedoSonar = 71,
    ArcWelder = 72,
    AnvilClang = 73,
    ConveyorHum = 74,
    ToasterDing = 75,
    ZiplineZip = 76,
    PaintballSplat = 77,
    HotPotatoTick = 78,
    CoasterLoop = 79,
    FishingReel = 80,
    WreckingGong = 81,
    BoxingPow = 82,
    OrchestraHarp = 83,
    SlingshotTwang = 84,
    SnowglobeChime = 85,
    ElevatorDing = 86,
    ElevatorDoor = 87,
    ElevatorButton = 88,
}

impl SfxKind {
    pub const COUNT: usize = 89;

    /// Canonical ordered list matching every `SfxKind` discriminant (`0..COUNT`).
    pub const ALL: [SfxKind; Self::COUNT] = [
        SfxKind::Dook,
        SfxKind::Jump,
        SfxKind::LadleClang,
        SfxKind::WoodCrash,
        SfxKind::GlassShatter,
        SfxKind::Splash,
        SfxKind::CannonBoom,
        SfxKind::NpcYelp,
        SfxKind::ChickenCluck,
        SfxKind::HoardChime,
        SfxKind::LandmarkFanfare,
        SfxKind::TrainHorn,
        SfxKind::ActivityChime,
        SfxKind::RaceGate,
        SfxKind::LaserZap,
        SfxKind::MagicChime,
        SfxKind::WindWhoosh,
        SfxKind::TubaHonk,
        SfxKind::BoingSpring,
        SfxKind::MagnetHum,
        SfxKind::PlungerPop,
        SfxKind::TimeSlowDown,
        SfxKind::TimeStopTick,
        SfxKind::TimeResumeBoom,
        SfxKind::SplatienSplat,
        SfxKind::SplatienPop,
        SfxKind::FireworkWhistle,
        SfxKind::DiscoGroove,
        SfxKind::SlipWhistle,
        SfxKind::BowlingStrike,
        SfxKind::ShrinkZap,
        SfxKind::KaijuRoar,
        SfxKind::MimeGlassBonk,
        SfxKind::PsiHum,
        SfxKind::CryoFreeze,
        SfxKind::BubblePop,
        SfxKind::WhoopeeFart,
        SfxKind::VendingCrash,
        SfxKind::ClownHonk,
        SfxKind::BrickYowch,
        SfxKind::PortalWhoosh,
        SfxKind::ThunderRecall,
        SfxKind::ScannerBeep,
        SfxKind::SecretDiscovery,
        SfxKind::RelicPickup,
        SfxKind::WaterDive,
        SfxKind::WaterBreach,
        SfxKind::WaterBubble,
        SfxKind::SwimStroke,
        SfxKind::ElectricZap,
        SfxKind::ChickenStampede,
        SfxKind::PinataBurst,
        SfxKind::TrainWhistle,
        SfxKind::BeeBuzz,
        SfxKind::UfoBeam,
        SfxKind::PieSplat,
        SfxKind::RubberSquawk,
        SfxKind::AirhornCheer,
        SfxKind::TongClack,
        SfxKind::KaraokeSinging,
        SfxKind::ReceiptWhip,
        SfxKind::BalloonSqueak,
        SfxKind::BubbleWrapPop,
        SfxKind::PinballDing,
        SfxKind::DominoClack,
        SfxKind::CuckooChime,
        SfxKind::MoleDig,
        SfxKind::OrbitalIon,
        SfxKind::HeliRotor,
        SfxKind::VolcanoMortar,
        SfxKind::AuctionGavel,
        SfxKind::TorpedoSonar,
        SfxKind::ArcWelder,
        SfxKind::AnvilClang,
        SfxKind::ConveyorHum,
        SfxKind::ToasterDing,
        SfxKind::ZiplineZip,
        SfxKind::PaintballSplat,
        SfxKind::HotPotatoTick,
        SfxKind::CoasterLoop,
        SfxKind::FishingReel,
        SfxKind::WreckingGong,
        SfxKind::BoxingPow,
        SfxKind::OrchestraHarp,
        SfxKind::SlingshotTwang,
        SfxKind::SnowglobeChime,
        SfxKind::ElevatorDing,
        SfxKind::ElevatorDoor,
        SfxKind::ElevatorButton,
    ];
}

/// Pure-Rust 16-bit signed mono PCM synthesis for all cartoon sound effects.
pub fn synthesize_pcm(kind: SfxKind) -> Vec<i16> {
    let sr = SAMPLE_RATE as f32;
    let dt = sr.recip();
    let mut seed: u32 = PRNG_SEED_BASE ^ (kind as u32).wrapping_mul(PRNG_KIND_MIX);
    let mut next_noise = || -> f32 {
        seed = seed.wrapping_mul(PRNG_LCG_MUL).wrapping_add(PRNG_LCG_INC);
        ((seed >> 16) as f32 / 32_768.0) - 1.0
    };

    let (duration, mut f) = build_synth(kind, dt);
    let total = (duration * sr) as usize;
    let mut pcm = Vec::with_capacity(total);
    for i in 0..total {
        let t = i as f32 / sr;
        let sample = f(t, next_noise()).clamp(-PCM_CLAMP_LIMIT, PCM_CLAMP_LIMIT);
        pcm.push((sample * i16::MAX as f32) as i16);
    }
    pcm
}

fn build_synth(kind: SfxKind, dt: f32) -> SynthSpec {
    match kind {
        SfxKind::Dook => {
            // Double cheerful ferret "dook-dook!" chirpy chirp
            (
                0.28,
                Box::new(|t: f32, _| {
                    let pulse = |p_start: f32| {
                        let u = t - p_start;
                        if u < 0.0 || u > 0.11 {
                            return 0.0;
                        }
                        let env = (u / 0.015).min(1.0) * (1.0 - u / 0.11).powf(1.4);
                        let freq = 620.0 + (u / 0.11) * 440.0 + (u * 80.0).sin() * 55.0;
                        ((u * freq * std::f32::consts::TAU).sin()
                            + 0.4 * (u * freq * 2.0 * std::f32::consts::TAU).sin())
                            * env
                            * 0.65
                    };
                    pulse(0.0) + pulse(0.14)
                }),
            )
        }
        SfxKind::Jump => (
            0.16,
            Box::new(|t: f32, _| {
                let u = t / 0.16;
                let freq = 240.0 + u * 520.0;
                let env = (1.0 - u).powf(1.2) * (t / 0.01).min(1.0);
                (t * freq * std::f32::consts::TAU).sin() * env * 0.5
            }),
        ),
        SfxKind::LadleClang => (
            0.42,
            Box::new(|t: f32, _| {
                let env = (-t * 7.5).exp();
                let a = (t * 880.0 * std::f32::consts::TAU).sin();
                let b = (t * 1412.0 * std::f32::consts::TAU).sin() * 0.7;
                let c = (t * 2180.0 * std::f32::consts::TAU).sin() * 0.45;
                (a + b + c) * env * 0.42
            }),
        ),
        SfxKind::WoodCrash => {
            let mut lp = 0.0_f32;
            (
                0.24,
                Box::new(move |t: f32, n: f32| {
                    let env = (-t * 15.0).exp();
                    lp += (n - lp) * 0.28;
                    let thud = (t * (140.0 - t * 280.0).max(50.0) * std::f32::consts::TAU).sin();
                    (lp * 0.7 + thud * 0.55) * env * 0.85
                }),
            )
        }
        SfxKind::GlassShatter => (
            0.34,
            Box::new(|t: f32, n: f32| {
                let env = (-t * 9.0).exp();
                let ring = (t * 3150.0 * std::f32::consts::TAU).sin() * 0.35
                    + (t * 4720.0 * std::f32::consts::TAU).sin() * 0.28;
                (n * 0.65 + ring) * env * 0.55
            }),
        ),
        SfxKind::Splash => {
            let mut lp = 0.0_f32;
            (
                0.38,
                Box::new(move |t: f32, n: f32| {
                    let env = (t / 0.02).min(1.0) * (-t * 6.5).exp();
                    lp += (n - lp) * (0.14 + 0.16 * (1.0 - t / 0.38).max(0.0));
                    lp * env * 0.9
                }),
            )
        }
        SfxKind::CannonBoom => {
            let mut lp = 0.0_f32;
            (
                0.65,
                Box::new(move |t: f32, n: f32| {
                    let env = (-t * 4.8).exp();
                    lp += (n - lp) * 0.12;
                    let sub = (t * (95.0 - t * 75.0).max(32.0) * std::f32::consts::TAU).sin();
                    (sub * 0.85 + lp * 0.95) * env * 0.88
                }),
            )
        }
        SfxKind::NpcYelp => (
            0.26,
            Box::new(|t: f32, _| {
                let u = t / 0.26;
                let env = (u / 0.08).min(1.0) * (1.0 - u).powf(0.8);
                let freq = 420.0 + (u * std::f32::consts::PI).sin() * 340.0;
                ((t * freq * std::f32::consts::TAU).sin()
                    + 0.35 * (t * freq * 1.98 * std::f32::consts::TAU).sin())
                    * env
                    * 0.45
            }),
        ),
        SfxKind::ChickenCluck => (
            0.24,
            Box::new(|t: f32, _| {
                let p = |s: f32| {
                    let u = t - s;
                    if u < 0.0 || u > 0.06 {
                        return 0.0;
                    }
                    let freq = 920.0 - u * 6200.0;
                    (u * freq.max(320.0) * std::f32::consts::TAU).sin() * (1.0 - u / 0.06) * 0.5
                };
                p(0.0) + p(0.08) + p(0.16)
            }),
        ),
        SfxKind::HoardChime => (
            0.52,
            Box::new(|t: f32, _| {
                let note = |s: f32, f: f32| {
                    let u = t - s;
                    if u < 0.0 {
                        return 0.0;
                    }
                    (u * f * std::f32::consts::TAU).sin() * (-u * 6.5).exp() * 0.35
                };
                note(0.0, 523.25) + note(0.08, 659.25) + note(0.16, 783.99) + note(0.24, 1046.5)
            }),
        ),
        SfxKind::LandmarkFanfare => (
            0.70,
            Box::new(|t: f32, _| {
                let note = |s: f32, f: f32| {
                    let u = t - s;
                    if u < 0.0 {
                        return 0.0;
                    }
                    let env = (u / 0.02).min(1.0) * (-u * 4.2).exp();
                    ((u * f * std::f32::consts::TAU).sin()
                        + 0.25 * (u * f * 2.0 * std::f32::consts::TAU).sin())
                        * env
                        * 0.30
                };
                note(0.0, 392.0) + note(0.11, 523.25) + note(0.22, 659.25) + note(0.34, 783.99)
            }),
        ),
        SfxKind::TrainHorn => (
            0.60,
            Box::new(|t: f32, _| {
                let env = (t / 0.04).min(1.0) * ((0.60 - t) / 0.14).clamp(0.0, 1.0);
                let a = (t * 277.18 * std::f32::consts::TAU).sin();
                let b = (t * 349.23 * std::f32::consts::TAU).sin();
                let c = (t * 415.30 * std::f32::consts::TAU).sin();
                (a + b + c) * 0.22 * env
            }),
        ),
        SfxKind::ActivityChime => (
            0.46,
            Box::new(|t: f32, _| {
                let sparkle = |s: f32, f: f32| {
                    let u = t - s;
                    if u < 0.0 {
                        return 0.0;
                    }
                    let env = (u / 0.012).min(1.0) * (-u * 7.8).exp();
                    ((u * f * std::f32::consts::TAU).sin()
                        + 0.35 * (u * f * 2.0 * std::f32::consts::TAU).sin())
                        * env
                        * 0.36
                };
                sparkle(0.0, 659.25) + sparkle(0.075, 880.0) + sparkle(0.15, 1318.5)
            }),
        ),
        SfxKind::RaceGate => (
            0.24,
            Box::new(|t: f32, _| {
                let ping = |s: f32, f: f32| {
                    let u = t - s;
                    if u < 0.0 {
                        return 0.0;
                    }
                    let env = (u / 0.008).min(1.0) * (-u * 14.0).exp();
                    ((u * f * std::f32::consts::TAU).sin()
                        + 0.25 * (u * f * 3.0 * std::f32::consts::TAU).sin())
                        * env
                        * 0.45
                };
                ping(0.0, 740.0) + ping(0.055, 1108.73)
            }),
        ),
        SfxKind::LaserZap => {
            // Sci-fi descending ruby laser pew + crisp electromagnetic buzz.
            let mut phase = 0.0_f32;
            (
                0.34,
                Box::new(move |t: f32, n: f32| {
                    let freq_hz = 220.0 + 2_250.0 * (-t * 14.5).exp();
                    phase = (phase + freq_hz * dt * std::f32::consts::TAU) % std::f32::consts::TAU;
                    let tone =
                        phase.sin() + 0.48 * (phase * 2.0).sin() + 0.26 * (phase * 3.0).sin();
                    let buzz = 0.72 + 0.28 * (t * 95.0 * std::f32::consts::TAU).sin();
                    let crackle = if t < 0.025 {
                        n * (1.0 - t / 0.025) * 0.35
                    } else {
                        0.0
                    };
                    let env = (t / 0.004).min(1.0)
                        * (-t * 6.0).exp()
                        * ((0.34 - t) / 0.03).clamp(0.0, 1.0);
                    ((tone * 0.55).tanh() * buzz + crackle) * env * 0.80
                }),
            )
        }
        SfxKind::MagicChime => {
            // Shimmering arpeggiated arcane sparkle + initial cartoon blink pop.
            let mut pop_phase = 0.0_f32;
            (
                0.58,
                Box::new(move |t: f32, _| {
                    let pop = if t < 0.07 {
                        let u = t / 0.07;
                        let freq_hz = 380.0 + 620.0 * u * u;
                        pop_phase += freq_hz * dt * std::f32::consts::TAU;
                        let env = (u / 0.18).min(1.0) * (1.0 - u).powf(1.3);
                        pop_phase.sin() * env * 0.55
                    } else {
                        0.0
                    };
                    let chime = |start_s: f32, freq_hz: f32| {
                        let u = t - start_s;
                        if u < 0.0 {
                            return 0.0;
                        }
                        let env = (u / 0.008).min(1.0) * (-u * 7.2).exp();
                        let a = (u * freq_hz * std::f32::consts::TAU).sin();
                        let b = (u * freq_hz * 1.007 * std::f32::consts::TAU).sin() * 0.55;
                        let overtone = (u * freq_hz * 2.756 * std::f32::consts::TAU).sin() * 0.22;
                        (a + b + overtone) * env * 0.22
                    };
                    let tail = ((0.58 - t) / 0.06).clamp(0.0, 1.0);
                    (pop + chime(0.02, 1_046.50)
                        + chime(0.075, 1_318.51)
                        + chime(0.13, 1_567.98)
                        + chime(0.185, 1_975.53)
                        + chime(0.24, 2_349.32))
                        * tail
                }),
            )
        }
        SfxKind::WindWhoosh => {
            // Filtered broadband gale gust with sweeping cutoff and airy whistle.
            let mut lp_fast = 0.0_f32;
            let mut lp_slow = 0.0_f32;
            let mut whistle_phase = 0.0_f32;
            (
                0.52,
                Box::new(move |t: f32, n: f32| {
                    let u = t / 0.52;
                    let gust = (u / 0.24).min(1.0)
                        * (1.0 - ((u - 0.24) / 0.76).clamp(0.0, 1.0)).powf(1.35);
                    let fast_alpha = 0.08 + 0.28 * gust;
                    let slow_alpha = 0.018 + 0.03 * gust;
                    lp_fast += (n - lp_fast) * fast_alpha;
                    lp_slow += (n - lp_slow) * slow_alpha;
                    let band = lp_fast - lp_slow * 0.65;
                    let whistle_hz = 420.0 + 360.0 * gust;
                    whistle_phase = (whistle_phase + whistle_hz * dt * std::f32::consts::TAU)
                        % std::f32::consts::TAU;
                    let whistle = whistle_phase.sin() * 0.10 * gust;
                    (band * 1.45 + whistle) * gust * 0.88
                }),
            )
        }
        SfxKind::TubaHonk => {
            // Comical brassy low-register tuba blast ("BWAAAAMP!").
            let mut phase = 0.0_f32;
            let mut attack_lp = 0.0_f32;
            (
                0.48,
                Box::new(move |t: f32, n: f32| {
                    let scoop = (t / 0.055).min(1.0);
                    let droop = ((t - 0.32) / 0.16).clamp(0.0, 1.0) * 8.0;
                    let vibrato = (t * 5.8 * std::f32::consts::TAU).sin() * 2.2;
                    let freq_hz = 80.0 + 18.0 * scoop + vibrato - droop;
                    phase = (phase + freq_hz * dt * std::f32::consts::TAU) % std::f32::consts::TAU;
                    let brass = phase.sin()
                        + 0.74 * (phase * 2.0).sin()
                        + 0.52 * (phase * 3.0).sin()
                        + 0.34 * (phase * 4.0).sin()
                        + 0.18 * (phase * 5.0).sin();
                    attack_lp += (n - attack_lp) * 0.22;
                    let chiff = if t < 0.045 {
                        attack_lp * (1.0 - t / 0.045) * 0.25
                    } else {
                        0.0
                    };
                    let env = (t / 0.022).min(1.0) * ((0.48 - t) / 0.13).clamp(0.0, 1.0);
                    ((brass * 0.58).tanh() + chiff) * env * 0.82
                }),
            )
        }
        SfxKind::BoingSpring => {
            // Classic bouncy cartoon spring pitch-wobble boing.
            let mut phase = 0.0_f32;
            (
                0.50,
                Box::new(move |t: f32, _| {
                    let base_hz = 185.0 + 255.0 * (1.0 - (-t * 5.2).exp());
                    let wobble_hz =
                        115.0 * (-t * 2.8).exp() * (t * 16.5 * std::f32::consts::TAU).sin();
                    let freq_hz = (base_hz + wobble_hz).max(90.0);
                    phase = (phase + freq_hz * dt * std::f32::consts::TAU) % std::f32::consts::TAU;
                    let spring =
                        phase.sin() + 0.44 * (phase * 2.0).sin() + 0.20 * (phase * 3.0).sin();
                    let env = (t / 0.008).min(1.0)
                        * (-t * 3.8).exp()
                        * ((0.50 - t) / 0.05).clamp(0.0, 1.0);
                    spring * env * 0.54
                }),
            )
        }
        SfxKind::MagnetHum => {
            // Pulsing sci-fi electromagnetic hum & warble.
            let mut phase_a = 0.0_f32;
            let mut phase_b = 0.0_f32;
            let mut phase_hi = 0.0_f32;
            (
                0.46,
                Box::new(move |t: f32, _| {
                    let lfo = (t * 9.5 * std::f32::consts::TAU).sin();
                    let fm = 1.0 + 0.075 * lfo;
                    let pulse = 0.64 + 0.36 * lfo;
                    phase_a =
                        (phase_a + 148.0 * fm * dt * std::f32::consts::TAU) % std::f32::consts::TAU;
                    phase_b =
                        (phase_b + 222.0 * fm * dt * std::f32::consts::TAU) % std::f32::consts::TAU;
                    phase_hi = (phase_hi + 592.0 * fm * dt * std::f32::consts::TAU)
                        % std::f32::consts::TAU;
                    let core = phase_a.sin() * 0.58 + phase_b.sin() * 0.42 + phase_hi.sin() * 0.18;
                    let env = (t / 0.035).min(1.0) * ((0.46 - t) / 0.10).clamp(0.0, 1.0);
                    (core * 1.15).tanh() * pulse * env * 0.72
                }),
            )
        }
        SfxKind::PlungerPop => {
            // Rubber suction pop + snappy elastic retract zip.
            let mut pop_phase = 0.0_f32;
            let mut zip_phase = 0.0_f32;
            let mut lp = 0.0_f32;
            (
                0.30,
                Box::new(move |t: f32, n: f32| {
                    lp += (n - lp) * 0.30;
                    if t < 0.095 {
                        let u = t / 0.095;
                        let freq_hz = 165.0 + 690.0 * u.powf(1.8);
                        pop_phase += freq_hz * dt * std::f32::consts::TAU;
                        let env = (u / 0.16).min(1.0) * (1.0 - ((u - 0.72) / 0.28).clamp(0.0, 1.0));
                        let slap = if u > 0.62 {
                            lp * (1.0 - (u - 0.62) / 0.38) * 0.35
                        } else {
                            0.0
                        };
                        ((pop_phase.sin() + 0.32 * (pop_phase * 2.0).sin()) * env * 0.68) + slap
                    } else {
                        let u = t - 0.095;
                        let frac = (u / 0.205).clamp(0.0, 1.0);
                        let freq_hz = 520.0 + 760.0 * frac;
                        zip_phase = (zip_phase + freq_hz * dt * std::f32::consts::TAU)
                            % std::f32::consts::TAU;
                        let env = (u / 0.01).min(1.0) * (-u * 13.0).exp();
                        (zip_phase.sin() * 0.55 + lp * 0.28) * env * 0.75
                    }
                }),
            )
        }
        SfxKind::TimeSlowDown => {
            // Deep descending pitch-warp whoosh into bullet time.
            let mut phase_a = 0.0_f32;
            let mut phase_sub = 0.0_f32;
            let mut lp = 0.0_f32;
            (
                0.56,
                Box::new(move |t: f32, n: f32| {
                    let u = (t / 0.56).clamp(0.0, 1.0);
                    let freq_hz = 56.0 + 325.0 * (-t * 5.2).exp();
                    phase_a =
                        (phase_a + freq_hz * dt * std::f32::consts::TAU) % std::f32::consts::TAU;
                    phase_sub = (phase_sub + (freq_hz * 0.5) * dt * std::f32::consts::TAU)
                        % std::f32::consts::TAU;
                    let cutoff = 0.04 + 0.24 * (1.0 - u);
                    lp += (n - lp) * cutoff;
                    let warp = phase_a.sin() * 0.52
                        + (phase_a * 1.5).sin() * 0.22
                        + phase_sub.sin() * 0.58;
                    let env = (t / 0.025).min(1.0) * ((0.56 - t) / 0.14).clamp(0.0, 1.0);
                    ((warp * 0.85).tanh() * 0.72 + lp * 0.55) * env * 0.84
                }),
            )
        }
        SfxKind::TimeStopTick => {
            // Heavy mechanical clock escapement tick + sub-bass freeze drop + icy ring.
            let mut drop_phase = 0.0_f32;
            let mut lp = 0.0_f32;
            (
                0.54,
                Box::new(move |t: f32, n: f32| {
                    lp += (n - lp) * 0.14;
                    let tick = if t < 0.045 {
                        let env = (-t * 95.0).exp();
                        ((t * 1_940.0 * std::f32::consts::TAU).sin() * 0.55
                            + (t * 3_280.0 * std::f32::consts::TAU).sin() * 0.35
                            + n * 0.45)
                            * env
                            * 0.82
                    } else {
                        0.0
                    };
                    let drop_t = (t - 0.03).max(0.0);
                    let freq_hz = 34.0 + 112.0 * (-drop_t * 9.5).exp();
                    drop_phase =
                        (drop_phase + freq_hz * dt * std::f32::consts::TAU) % std::f32::consts::TAU;
                    let sub_env = (drop_t / 0.012).min(1.0) * (-drop_t * 4.4).exp();
                    let bass =
                        (drop_phase.sin() * 0.85 + (drop_phase * 2.0).sin() * 0.22 + lp * 0.30)
                            * sub_env
                            * 0.82;
                    let crystal_env = (drop_t / 0.02).min(1.0) * (-drop_t * 6.8).exp();
                    let crystal = ((t * 1_760.0 * std::f32::consts::TAU).sin() * 0.14
                        + (t * 2_637.0 * std::f32::consts::TAU).sin() * 0.10)
                        * crystal_env;
                    let tail = ((0.54 - t) / 0.04).clamp(0.0, 1.0);
                    (tick + bass + crystal) * tail
                }),
            )
        }
        SfxKind::TimeResumeBoom => {
            // Reverse pitch-up snap + resonant bass shatter release.
            let mut rise_phase = 0.0_f32;
            let mut boom_phase = 0.0_f32;
            let mut lp = 0.0_f32;
            (
                0.58,
                Box::new(move |t: f32, n: f32| {
                    lp += (n - lp) * 0.16;
                    if t < 0.17 {
                        let u = t / 0.17;
                        let freq_hz = 68.0 + 590.0 * u * u;
                        rise_phase = (rise_phase + freq_hz * dt * std::f32::consts::TAU)
                            % std::f32::consts::TAU;
                        let env = u.powf(1.4);
                        (rise_phase.sin() * 0.58 + (rise_phase * 2.0).sin() * 0.26 + lp * 0.35)
                            * env
                            * 0.72
                    } else {
                        let u = t - 0.17;
                        let freq_hz = 38.0 + 125.0 * (-u * 10.0).exp();
                        boom_phase = (boom_phase + freq_hz * dt * std::f32::consts::TAU)
                            % std::f32::consts::TAU;
                        let sub_env = (-u * 5.2).exp();
                        let snap = if u < 0.035 {
                            (1.0 - u / 0.035)
                                * (n * 0.65 + (u * 2_950.0 * std::f32::consts::TAU).sin() * 0.45)
                        } else {
                            0.0
                        };
                        let glass = ((u * 2_217.0 * std::f32::consts::TAU).sin() * 0.22
                            + (u * 3_520.0 * std::f32::consts::TAU).sin() * 0.16)
                            * (-u * 8.5).exp();
                        let boom = (boom_phase.sin() * 0.90 + lp * 0.70) * sub_env * 0.85;
                        let tail = ((0.58 - t) / 0.05).clamp(0.0, 1.0);
                        ((boom + snap * 0.72 + glass).tanh()) * tail * 0.92
                    }
                }),
            )
        }
        SfxKind::SplatienSplat => {
            // Squishy wet alien pop-splat + cute high extraterrestrial chirp.
            let mut splat_phase = 0.0_f32;
            let mut chirp_phase = 0.0_f32;
            let mut lp = 0.0_f32;
            (
                0.38,
                Box::new(move |t: f32, n: f32| {
                    let splat_env = (t / 0.008).min(1.0) * (-t * 16.0).exp();
                    lp += (n - lp) * (0.15 + 0.35 * splat_env);
                    let splat_hz = 135.0
                        + 310.0 * (-t * 24.0).exp() * (t * 42.0 * std::f32::consts::TAU).cos();
                    splat_phase = (splat_phase + splat_hz.max(70.0) * dt * std::f32::consts::TAU)
                        % std::f32::consts::TAU;
                    let splat = (splat_phase.sin() * 0.58 + lp * 0.72) * splat_env * 0.82;

                    let chirp = if t >= 0.08 && t < 0.34 {
                        let u = (t - 0.08) / 0.26;
                        let warble = (u * 7.5 * std::f32::consts::TAU).sin() * 95.0;
                        let freq_hz = 960.0 + 520.0 * (u * std::f32::consts::PI).sin() + warble;
                        chirp_phase = (chirp_phase + freq_hz * dt * std::f32::consts::TAU)
                            % std::f32::consts::TAU;
                        let env = (u / 0.12).min(1.0) * (1.0 - u).powf(1.1);
                        (chirp_phase.sin() + 0.30 * (chirp_phase * 2.0).sin()) * env * 0.44
                    } else {
                        0.0
                    };
                    splat + chirp
                }),
            )
        }
        SfxKind::SplatienPop => {
            // Bouncy alien multi-pop explosion + sparkly squeak burst.
            let mut lp = 0.0_f32;
            (
                0.50,
                Box::new(move |t: f32, n: f32| {
                    lp += (n - lp) * 0.18;
                    let alien_pop = |start_s: f32, base_hz: f32, sweep_hz: f32| {
                        let u = t - start_s;
                        if !(0.0..=0.14).contains(&u) {
                            return 0.0;
                        }
                        let frac = u / 0.14;
                        let freq = base_hz + sweep_hz * (1.0 - frac).powf(1.5);
                        let env = (u / 0.008).min(1.0) * (-u * 18.0).exp();
                        ((u * freq * std::f32::consts::TAU).sin()
                            + 0.35 * (u * freq * 2.0 * std::f32::consts::TAU).sin())
                            * env
                            * 0.56
                    };
                    let blast_u = (t - 0.12).max(0.0);
                    let blast_env = if t >= 0.12 {
                        (blast_u / 0.012).min(1.0) * (-blast_u * 7.2).exp()
                    } else {
                        0.0
                    };
                    let sub_hz = 62.0 + 140.0 * (-blast_u * 14.0).exp();
                    let blast = ((blast_u * sub_hz * std::f32::consts::TAU).sin() * 0.65
                        + lp * 0.62)
                        * blast_env
                        * 0.85;
                    let tail = ((0.50 - t) / 0.04).clamp(0.0, 1.0);
                    (alien_pop(0.0, 260.0, 560.0)
                        + alien_pop(0.07, 340.0, 680.0)
                        + alien_pop(0.14, 460.0, 780.0)
                        + blast)
                        * tail
                }),
            )
        }
        SfxKind::FireworkWhistle => {
            // Rising whistling bottle-rocket shriek + sparkling firework crackle tail.
            let mut whistle_phase = 0.0_f32;
            let mut hiss_lp = 0.0_f32;
            (
                0.64,
                Box::new(move |t: f32, n: f32| {
                    hiss_lp += (n - hiss_lp) * 0.36;
                    let whistle = if t < 0.42 {
                        let u = t / 0.42;
                        let vibrato = (t * 28.0 * std::f32::consts::TAU).sin() * 48.0;
                        let freq_hz = 880.0 + 1_820.0 * u.powf(1.35) + vibrato;
                        whistle_phase = (whistle_phase + freq_hz * dt * std::f32::consts::TAU)
                            % std::f32::consts::TAU;
                        let env = (u / 0.10).min(1.0) * ((0.42 - t) / 0.05).clamp(0.0, 1.0);
                        (whistle_phase.sin() * 0.56
                            + (whistle_phase * 2.0).sin() * 0.18
                            + hiss_lp * 0.22)
                            * env
                            * 0.72
                    } else {
                        0.0
                    };
                    let crackle = if t >= 0.36 {
                        let u = t - 0.36;
                        let pop_gate = ((u * 46.0).sin().abs().powf(6.0) + 0.18).min(1.0);
                        let env = (u / 0.015).min(1.0) * (-u * 7.5).exp();
                        let spark = (u * 3_420.0 * std::f32::consts::TAU).sin() * 0.28 + n * 0.78;
                        spark * pop_gate * env * 0.74
                    } else {
                        0.0
                    };
                    let tail = ((0.64 - t) / 0.04).clamp(0.0, 1.0);
                    (whistle + crackle) * tail
                }),
            )
        }
        SfxKind::DiscoGroove => {
            // Funky synth bass-chord stab with wah-wah swell.
            let mut bass_phase = 0.0_f32;
            (
                0.52,
                Box::new(move |t: f32, _| {
                    let bass_hz = 55.0 + 55.0 * (-t * 18.0).exp();
                    bass_phase =
                        (bass_phase + bass_hz * dt * std::f32::consts::TAU) % std::f32::consts::TAU;
                    let bass_env = (t / 0.008).min(1.0) * (-t * 5.2).exp();
                    let bass =
                        (bass_phase.sin() + 0.45 * (bass_phase * 2.0).sin()) * bass_env * 0.52;

                    let wah = 0.55 + 0.45 * (t * 6.5 * std::f32::consts::TAU).sin().abs();
                    let chord_env = (t / 0.014).min(1.0) * (-t * 4.6).exp();
                    let chord_freqs = [220.0_f32, 261.63, 329.63, 392.0, 493.88];
                    let mut chord = 0.0_f32;
                    for &f in &chord_freqs {
                        chord += (t * f * std::f32::consts::TAU).sin()
                            + 0.24 * (t * f * 2.0 * std::f32::consts::TAU).sin();
                    }
                    let tail = ((0.52 - t) / 0.05).clamp(0.0, 1.0);
                    ((bass + chord * 0.13 * wah * chord_env) * 1.15).tanh() * tail * 0.84
                }),
            )
        }
        SfxKind::SlipWhistle => {
            // Classic cartoon ascending-descending slide whistle ("wheee-woooop!").
            let mut phase = 0.0_f32;
            let mut breath_lp = 0.0_f32;
            (
                0.46,
                Box::new(move |t: f32, n: f32| {
                    breath_lp += (n - breath_lp) * 0.25;
                    let freq_hz = if t < 0.19 {
                        let u = t / 0.19;
                        460.0 + 1_220.0 * u.powf(1.25)
                    } else {
                        let u = ((t - 0.19) / 0.27).clamp(0.0, 1.0);
                        1_680.0 - 1_340.0 * u.powf(0.9)
                    };
                    phase = (phase + freq_hz * dt * std::f32::consts::TAU) % std::f32::consts::TAU;
                    let env = (t / 0.015).min(1.0) * ((0.46 - t) / 0.06).clamp(0.0, 1.0);
                    let whistle =
                        phase.sin() * 0.72 + (phase * 2.0).sin() * 0.14 + breath_lp * 0.08;
                    whistle * env * 0.74
                }),
            )
        }
        SfxKind::BowlingStrike => {
            // Crisp hardwood ball strike + staggered hollow wooden bowling pin clatter scatter.
            let mut lp = 0.0_f32;
            const PIN_HITS: [(f32, f32, f32); 7] = [
                (0.000, 740.0, 0.78),
                (0.032, 1_120.0, 0.62),
                (0.068, 890.0, 0.56),
                (0.115, 1_360.0, 0.50),
                (0.172, 680.0, 0.44),
                (0.240, 1_240.0, 0.36),
                (0.325, 960.0, 0.28),
            ];
            (
                0.60,
                Box::new(move |t: f32, n: f32| {
                    lp += (n - lp) * 0.34;
                    let mut sum = 0.0_f32;
                    for &(start_s, freq_hz, amp) in &PIN_HITS {
                        let u = t - start_s;
                        if u < 0.0 || u > 0.18 {
                            continue;
                        }
                        let env = (u / 0.003).min(1.0) * (-u * 26.0).exp();
                        let wood = (u * freq_hz * std::f32::consts::TAU).sin() * 0.58
                            + (u * freq_hz * 1.48 * std::f32::consts::TAU).sin() * 0.32
                            + (u * freq_hz * 2.34 * std::f32::consts::TAU).sin() * 0.16;
                        let knock = if u < 0.012 {
                            lp * (1.0 - u / 0.012) * 0.55
                        } else {
                            0.0
                        };
                        sum += (wood + knock) * env * amp;
                    }
                    let ball_thud = (t * (135.0 - t * 180.0).max(55.0) * std::f32::consts::TAU)
                        .sin()
                        * (-t * 14.0).exp()
                        * 0.55;
                    let tail = ((0.60 - t) / 0.05).clamp(0.0, 1.0);
                    ((sum * 0.68 + ball_thud).tanh()) * tail * 0.88
                }),
            )
        }
        SfxKind::ShrinkZap => {
            // Playful descending sci-fi miniaturizer warble ray.
            let mut phase = 0.0_f32;
            (
                0.46,
                Box::new(move |t: f32, _| {
                    let u = (t / 0.46).clamp(0.0, 1.0);
                    let base_hz = 230.0 + 1_680.0 * (-t * 6.2).exp();
                    let wobble_hz =
                        175.0 * (1.0 - u * 0.55) * (t * 24.0 * std::f32::consts::TAU).sin();
                    let freq_hz = (base_hz + wobble_hz).max(110.0);
                    phase = (phase + freq_hz * dt * std::f32::consts::TAU) % std::f32::consts::TAU;
                    let ring = 0.76 + 0.24 * (t * 48.0 * std::f32::consts::TAU).sin();
                    let env = (t / 0.008).min(1.0) * ((0.46 - t) / 0.08).clamp(0.0, 1.0);
                    let tone =
                        phase.sin() + 0.36 * (phase * 2.0).sin() + 0.16 * (phase * 3.0).sin();
                    (tone * 0.58).tanh() * ring * env * 0.78
                }),
            )
        }
        SfxKind::KaijuRoar => {
            // Deep playful monstrous kaiju bass rumble roar with gritty brassy sweep.
            let mut core_phase = 0.0_f32;
            let mut sub_phase = 0.0_f32;
            let mut lp = 0.0_f32;
            (
                0.72,
                Box::new(move |t: f32, n: f32| {
                    let u = (t / 0.72).clamp(0.0, 1.0);
                    let arch = (u * std::f32::consts::PI).sin();
                    let growl_mod = (t * 23.0 * std::f32::consts::TAU).sin() * 14.0;
                    let freq_hz = (58.0 + 78.0 * arch - 24.0 * u + growl_mod).max(38.0);
                    core_phase =
                        (core_phase + freq_hz * dt * std::f32::consts::TAU) % std::f32::consts::TAU;
                    sub_phase = (sub_phase + (freq_hz * 0.5) * dt * std::f32::consts::TAU)
                        % std::f32::consts::TAU;
                    lp += (n - lp) * (0.10 + 0.14 * arch);
                    let brass = core_phase.sin() * 0.65
                        + (core_phase * 2.0).sin() * 0.50
                        + (core_phase * 3.0).sin() * 0.36
                        + (core_phase * 4.5).sin() * 0.20
                        + sub_phase.sin() * 0.72;
                    let env = (t / 0.055).min(1.0) * ((0.72 - t) / 0.18).clamp(0.0, 1.0);
                    ((brass * 0.85 + lp * 0.68).tanh()) * env * 0.90
                }),
            )
        }
        SfxKind::MimeGlassBonk => {
            // Hollow cartoon invisible-glass *THUNK!* impact with crisp pane resonance.
            let mut thud_phase = 0.0_f32;
            let mut lp = 0.0_f32;
            (
                0.32,
                Box::new(move |t: f32, n: f32| {
                    lp += (n - lp) * 0.32;
                    let thud_hz = 135.0 + 145.0 * (-t * 28.0).exp();
                    thud_phase =
                        (thud_phase + thud_hz * dt * std::f32::consts::TAU) % std::f32::consts::TAU;
                    let cavity_env = (t / 0.004).min(1.0) * (-t * 16.5).exp();
                    let thud = (thud_phase.sin() * 0.78 + (thud_phase * 2.15).sin() * 0.30)
                        * cavity_env
                        * 0.85;
                    let glass_env = (t / 0.003).min(1.0) * (-t * 12.0).exp();
                    let pane = ((t * 688.0 * std::f32::consts::TAU).sin() * 0.42
                        + (t * 1_195.0 * std::f32::consts::TAU).sin() * 0.32
                        + (t * 1_890.0 * std::f32::consts::TAU).sin() * 0.22)
                        * glass_env;
                    let slap = if t < 0.018 {
                        lp * (1.0 - t / 0.018) * 0.55
                    } else {
                        0.0
                    };
                    let tail = ((0.32 - t) / 0.035).clamp(0.0, 1.0);
                    ((thud + pane + slap) * 0.95).tanh() * tail * 0.88
                }),
            )
        }
        SfxKind::PsiHum => {
            // Ethereal sci-fi telekinetic warble chime with swirling harmonic resonance.
            let mut phase_a = 0.0_f32;
            let mut phase_b = 0.0_f32;
            let mut phase_hi = 0.0_f32;
            (
                0.50,
                Box::new(move |t: f32, _| {
                    let u = (t / 0.50).clamp(0.0, 1.0);
                    let warble = (t * 7.8 * std::f32::consts::TAU).sin();
                    let fm = 1.0 + 0.055 * warble;
                    let lift = 1.0 + 0.14 * u;
                    phase_a = (phase_a + 329.63 * fm * lift * dt * std::f32::consts::TAU)
                        % std::f32::consts::TAU;
                    phase_b = (phase_b + 493.88 * fm * lift * dt * std::f32::consts::TAU)
                        % std::f32::consts::TAU;
                    phase_hi = (phase_hi
                        + 987.77 * (1.0 - 0.04 * warble) * dt * std::f32::consts::TAU)
                        % std::f32::consts::TAU;
                    let shimmer = 0.68 + 0.32 * (t * 15.6 * std::f32::consts::TAU).cos();
                    let chord = phase_a.sin() * 0.48
                        + phase_b.sin() * 0.38
                        + phase_hi.sin() * 0.28 * shimmer
                        + (phase_a * 2.0).sin() * 0.16;
                    let env = (t / 0.03).min(1.0) * ((0.50 - t) / 0.12).clamp(0.0, 1.0);
                    (chord * 0.95).tanh() * env * 0.78
                }),
            )
        }
        SfxKind::CryoFreeze => {
            // Sparkling crystalline freeze crackle + icy high-frequency frost chimes.
            let mut lp = 0.0_f32;
            let mut whoosh_phase = 0.0_f32;
            const ICE_PINGS: [(f32, f32, f32); 6] = [
                (0.000, 2_349.0, 0.42),
                (0.042, 3_136.0, 0.38),
                (0.088, 3_951.0, 0.34),
                (0.140, 2_794.0, 0.36),
                (0.195, 4_698.0, 0.30),
                (0.265, 5_274.0, 0.24),
            ];
            (
                0.48,
                Box::new(move |t: f32, n: f32| {
                    lp += (n - lp) * 0.20;
                    let hp_frost = n - lp;
                    let crackle_gate = ((t * 62.0).sin().abs().powf(5.0) + 0.16).min(1.0);
                    let frost_env = (t / 0.012).min(1.0) * (-t * 5.8).exp();
                    let crackle = hp_frost * crackle_gate * frost_env * 0.78;

                    let mut chimes = 0.0_f32;
                    for &(start_s, freq_hz, amp) in &ICE_PINGS {
                        let u = t - start_s;
                        if u < 0.0 || u > 0.24 {
                            continue;
                        }
                        let env = (u / 0.004).min(1.0) * (-u * 14.0).exp();
                        let crystal = (u * freq_hz * std::f32::consts::TAU).sin() * 0.68
                            + (u * freq_hz * 1.498 * std::f32::consts::TAU).sin() * 0.32;
                        chimes += crystal * env * amp;
                    }

                    let cold_hz = 160.0 + 380.0 * (-t * 7.5).exp();
                    whoosh_phase = (whoosh_phase + cold_hz * dt * std::f32::consts::TAU)
                        % std::f32::consts::TAU;
                    let chill = whoosh_phase.sin() * 0.22 * (-t * 6.0).exp();
                    let tail = ((0.48 - t) / 0.05).clamp(0.0, 1.0);
                    ((chimes + crackle + chill) * 0.92).tanh() * tail * 0.84
                }),
            )
        }
        SfxKind::BubblePop => {
            // Juicy rising cartoon *BLOOP-POP!* liquid bubble swell into crisp pop snap.
            let mut bloop_phase = 0.0_f32;
            let mut pop_phase = 0.0_f32;
            (
                0.30,
                Box::new(move |t: f32, n: f32| {
                    let bloop = if t < 0.135 {
                        let u = t / 0.135;
                        let freq_hz = 250.0 + 680.0 * u.powf(1.9);
                        bloop_phase = (bloop_phase + freq_hz * dt * std::f32::consts::TAU)
                            % std::f32::consts::TAU;
                        let env = (u / 0.14).min(1.0) * (1.0 - ((u - 0.75) / 0.25).clamp(0.0, 1.0));
                        (bloop_phase.sin() + 0.22 * (bloop_phase * 2.0).sin()) * env * 0.68
                    } else {
                        0.0
                    };
                    let pop = if t >= 0.155 {
                        let u = t - 0.155;
                        let frac = (u / 0.145).clamp(0.0, 1.0);
                        let freq_hz = 440.0 + 1_360.0 * frac.powf(0.75);
                        pop_phase = (pop_phase + freq_hz * dt * std::f32::consts::TAU)
                            % std::f32::consts::TAU;
                        let env = (u / 0.004).min(1.0) * (-u * 28.0).exp();
                        let snap = if u < 0.014 {
                            n * (1.0 - u / 0.014) * 0.45
                        } else {
                            0.0
                        };
                        (pop_phase.sin() * 0.85 + snap) * env * 0.88
                    } else {
                        0.0
                    };
                    let tail = ((0.30 - t) / 0.025).clamp(0.0, 1.0);
                    (bloop + pop) * tail
                }),
            )
        }
        SfxKind::WhoopeeFart => {
            // Classic comical rubbery raspberry *PRRRRBT!* with fluttery reed sputter.
            let mut reed_phase = 0.0_f32;
            let mut lp = 0.0_f32;
            (
                0.56,
                Box::new(move |t: f32, n: f32| {
                    let u = (t / 0.56).clamp(0.0, 1.0);
                    let flutter = (t * 19.5 * std::f32::consts::TAU).sin() * 9.5;
                    let reed_hz = (74.0 - 29.0 * u.powf(1.3) + flutter).max(34.0);
                    reed_phase =
                        (reed_phase + reed_hz * dt * std::f32::consts::TAU) % std::f32::consts::TAU;
                    // Saw-like rubbery buzz shaped through dual nasal formants.
                    let buzz = reed_phase.sin() * 0.62
                        + (reed_phase * 2.0).sin() * 0.56
                        + (reed_phase * 3.0).sin() * 0.46
                        + (reed_phase * 4.0).sin() * 0.34
                        + (reed_phase * 5.0).sin() * 0.24
                        + (reed_phase * 6.0).sin() * 0.16;
                    let formant = 0.65 + 0.35 * (t * 215.0 * std::f32::consts::TAU).sin();
                    lp += (n - lp) * 0.18;
                    let sputter = if u > 0.72 {
                        let s = (t * 32.0 * std::f32::consts::TAU).sin();
                        if s > -0.15 { 1.0 } else { 0.28 }
                    } else {
                        1.0
                    };
                    let env = (t / 0.018).min(1.0) * ((0.56 - t) / 0.08).clamp(0.0, 1.0);
                    (((buzz * 0.95).tanh() * formant) + lp * 0.32) * sputter * env * 0.86
                }),
            )
        }
        SfxKind::VendingCrash => {
            // Heavy ACME metallic cabinet smash + bouncing coin-dispense rattle tail.
            let mut sub_phase = 0.0_f32;
            let mut lp = 0.0_f32;
            const COIN_PINGS: [(f32, f32, f32); 7] = [
                (0.145, 3_420.0, 0.36),
                (0.205, 4_280.0, 0.34),
                (0.268, 3_890.0, 0.30),
                (0.330, 4_960.0, 0.28),
                (0.402, 3_640.0, 0.24),
                (0.470, 5_180.0, 0.20),
                (0.545, 4_120.0, 0.16),
            ];
            (
                0.68,
                Box::new(move |t: f32, n: f32| {
                    lp += (n - lp) * 0.22;
                    let sub_hz = 38.0 + 78.0 * (-t * 14.0).exp();
                    sub_phase =
                        (sub_phase + sub_hz * dt * std::f32::consts::TAU) % std::f32::consts::TAU;
                    let thud = (sub_phase.sin() * 0.88 + lp * 0.78) * (-t * 7.8).exp() * 0.88;

                    let metal_env = (t / 0.003).min(1.0) * (-t * 8.5).exp();
                    let metal = ((t * 412.0 * std::f32::consts::TAU).sin() * 0.44
                        + (t * 687.0 * std::f32::consts::TAU).sin() * 0.36
                        + (t * 1_134.0 * std::f32::consts::TAU).sin() * 0.28
                        + (t * 1_785.0 * std::f32::consts::TAU).sin() * 0.20)
                        * metal_env;

                    let mut coins = 0.0_f32;
                    for &(start_s, freq_hz, amp) in &COIN_PINGS {
                        let u = t - start_s;
                        if u < 0.0 || u > 0.15 {
                            continue;
                        }
                        let env = (u / 0.002).min(1.0) * (-u * 24.0).exp();
                        let ring = (u * freq_hz * std::f32::consts::TAU).sin() * 0.65
                            + (u * freq_hz * 1.38 * std::f32::consts::TAU).sin() * 0.35;
                        coins += ring * env * amp;
                    }
                    let tail = ((0.68 - t) / 0.06).clamp(0.0, 1.0);
                    ((thud + metal + coins) * 0.92).tanh() * tail * 0.90
                }),
            )
        }
        SfxKind::ClownHonk => {
            // Bright nasal double-tone circus clown bulb horn (*HONK-SQUEAK!*).
            let mut phase_a = 0.0_f32;
            let mut phase_b = 0.0_f32;
            (
                0.42,
                Box::new(move |t: f32, _| {
                    let honk = if t < 0.175 {
                        let u = t / 0.175;
                        let freq_hz = 384.0 + 26.0 * (u * std::f32::consts::PI).sin();
                        phase_a = (phase_a + freq_hz * dt * std::f32::consts::TAU)
                            % std::f32::consts::TAU;
                        let reed = phase_a.sin() * 0.45
                            + (phase_a * 2.0).sin() * 0.62
                            + (phase_a * 3.0).sin() * 0.48
                            + (phase_a * 4.0).sin() * 0.24
                            + (phase_a * 5.0).sin() * 0.30;
                        let env = (u / 0.08).min(1.0) * (1.0 - ((u - 0.78) / 0.22).clamp(0.0, 1.0));
                        (reed * 0.78).tanh() * env * 0.80
                    } else {
                        0.0
                    };
                    let squeak = if (0.205..0.405).contains(&t) {
                        let u = (t - 0.205) / 0.200;
                        let freq_hz = 524.0 + 78.0 * u;
                        phase_b = (phase_b + freq_hz * dt * std::f32::consts::TAU)
                            % std::f32::consts::TAU;
                        let reed = phase_b.sin() * 0.42
                            + (phase_b * 2.0).sin() * 0.60
                            + (phase_b * 3.0).sin() * 0.46
                            + (phase_b * 5.0).sin() * 0.28;
                        let env = (u / 0.08).min(1.0) * (1.0 - ((u - 0.75) / 0.25).clamp(0.0, 1.0));
                        (reed * 0.80).tanh() * env * 0.82
                    } else {
                        0.0
                    };
                    honk + squeak
                }),
            )
        }
        SfxKind::BrickYowch => {
            // Sharp plastic brick snap click + comical high-pitched *YOWCH!* pain yelp.
            let mut yelp_phase = 0.0_f32;
            (
                0.36,
                Box::new(move |t: f32, n: f32| {
                    let click = if t < 0.016 {
                        let env = (-t * 210.0).exp();
                        ((t * 2_450.0 * std::f32::consts::TAU).sin() * 0.55 + n * 0.65) * env * 0.85
                    } else {
                        0.0
                    };
                    let yelp = if t >= 0.012 {
                        let u = ((t - 0.012) / 0.348).clamp(0.0, 1.0);
                        let arch = if u < 0.32 {
                            u / 0.32
                        } else {
                            1.0 - ((u - 0.32) / 0.68).powf(0.85)
                        };
                        let quiver = (t * 34.0 * std::f32::consts::TAU).sin() * 68.0 * arch;
                        let freq_hz = 520.0 + 860.0 * arch + quiver;
                        yelp_phase = (yelp_phase + freq_hz * dt * std::f32::consts::TAU)
                            % std::f32::consts::TAU;
                        let voice = yelp_phase.sin() * 0.65
                            + (yelp_phase * 2.0).sin() * 0.42
                            + (yelp_phase * 3.0).sin() * 0.22;
                        let env = (u / 0.06).min(1.0) * (1.0 - u).powf(0.75);
                        (voice * 0.72).tanh() * env * 0.82
                    } else {
                        0.0
                    };
                    let tail = ((0.36 - t) / 0.03).clamp(0.0, 1.0);
                    (click + yelp) * tail
                }),
            )
        }
        SfxKind::PortalWhoosh => {
            // Sci-fi shimmering wormhole warp with sweeping filter & dual counter-harmonics.
            let mut rise_phase = 0.0_f32;
            let mut warp_phase = 0.0_f32;
            let mut lp_fast = 0.0_f32;
            let mut lp_slow = 0.0_f32;
            (
                0.58,
                Box::new(move |t: f32, n: f32| {
                    let u = (t / 0.58).clamp(0.0, 1.0);
                    let arch = (u * std::f32::consts::PI).sin();
                    lp_fast += (n - lp_fast) * (0.09 + 0.30 * arch);
                    lp_slow += (n - lp_slow) * (0.02 + 0.04 * arch);
                    let band = (lp_fast - lp_slow * 0.70) * 1.15;

                    let rise_hz = 170.0
                        + 790.0 * u.powf(1.4)
                        + (t * 11.5 * std::f32::consts::TAU).sin() * 45.0;
                    rise_phase =
                        (rise_phase + rise_hz * dt * std::f32::consts::TAU) % std::f32::consts::TAU;
                    let warp_hz =
                        520.0 - 290.0 * u + (t * 8.2 * std::f32::consts::TAU).cos() * 32.0;
                    warp_phase =
                        (warp_phase + warp_hz * dt * std::f32::consts::TAU) % std::f32::consts::TAU;
                    let shimmer = rise_phase.sin() * 0.42
                        + warp_phase.sin() * 0.36
                        + (rise_phase * 2.0).sin() * 0.18;
                    let env = (u / 0.16).min(1.0) * ((0.58 - t) / 0.14).clamp(0.0, 1.0);
                    ((shimmer + band * 0.65) * 0.95).tanh() * env * 0.84
                }),
            )
        }
        SfxKind::ThunderRecall => {
            // Crackling lightning clap + heavy hammer anvil strike + booming bass thunder roll.
            let mut bass_phase = 0.0_f32;
            let mut lp = 0.0_f32;
            (
                0.66,
                Box::new(move |t: f32, n: f32| {
                    lp += (n - lp) * 0.14;
                    let zap = if t < 0.16 {
                        let gate = ((t * 58.0).sin().abs().powf(4.0) + 0.22).min(1.0);
                        let env = (t / 0.003).min(1.0) * (-t * 14.0).exp();
                        let spark =
                            (t * 2_580.0 * std::f32::consts::TAU).sin() * 0.38 + (n - lp) * 0.95;
                        spark * gate * env * 0.90
                    } else {
                        0.0
                    };
                    let anvil_t = (t - 0.045).max(0.0);
                    let anvil = if t >= 0.045 {
                        let env = (anvil_t / 0.004).min(1.0) * (-anvil_t * 11.5).exp();
                        ((anvil_t * 588.0 * std::f32::consts::TAU).sin() * 0.45
                            + (anvil_t * 942.0 * std::f32::consts::TAU).sin() * 0.32
                            + (anvil_t * 1_510.0 * std::f32::consts::TAU).sin() * 0.20)
                            * env
                            * 0.72
                    } else {
                        0.0
                    };
                    let bass_hz = 34.0 + 68.0 * (-anvil_t * 6.5).exp();
                    bass_phase =
                        (bass_phase + bass_hz * dt * std::f32::consts::TAU) % std::f32::consts::TAU;
                    let thunder_env = (t / 0.025).min(1.0) * (-t * 3.6).exp();
                    let thunder = (bass_phase.sin() * 0.85 + lp * 0.82) * thunder_env * 0.86;
                    let tail = ((0.66 - t) / 0.07).clamp(0.0, 1.0);
                    ((zap + anvil + thunder) * 0.90).tanh() * tail * 0.92
                }),
            )
        }
        SfxKind::ScannerBeep => {
            // Crisp retail self-checkout *BEEP-BEEP!* + cheeky dual-tone price buzzer.
            (
                0.44,
                Box::new(move |t: f32, _| {
                    let beep = |start_s: f32, dur_s: f32, freq_hz: f32| -> f32 {
                        let u = t - start_s;
                        if u < 0.0 || u > dur_s {
                            return 0.0;
                        }
                        let env = (u / 0.004).min(1.0) * ((dur_s - u) / 0.008).clamp(0.0, 1.0);
                        let raw = (u * freq_hz * std::f32::consts::TAU).sin()
                            + 0.30 * (u * freq_hz * 3.0 * std::f32::consts::TAU).sin();
                        (raw * 1.15).tanh() * env * 0.62
                    };
                    let buzz = if (0.215..0.415).contains(&t) {
                        let u = t - 0.215;
                        let env = (u / 0.008).min(1.0) * ((0.200 - u) / 0.025).clamp(0.0, 1.0);
                        let a = (u * 440.0 * std::f32::consts::TAU).sin()
                            + 0.38 * (u * 880.0 * std::f32::consts::TAU).sin();
                        let b = (u * 554.37 * std::f32::consts::TAU).sin()
                            + 0.28 * (u * 1_108.73 * std::f32::consts::TAU).sin();
                        ((a + b) * 0.58).tanh() * env * 0.58
                    } else {
                        0.0
                    };
                    beep(0.00, 0.075, 2_480.0) + beep(0.105, 0.075, 2_480.0) + buzz
                }),
            )
        }
        SfxKind::SecretDiscovery => {
            // Mystical ascending Lydian harp/chime arpeggio with gentle shimmer tail.
            const HARP_NOTES: [(f32, f32, f32); 7] = [
                (0.000, 293.66, 0.30),   // D4
                (0.085, 440.00, 0.28),   // A4
                (0.170, 587.33, 0.28),   // D5
                (0.255, 739.99, 0.26),   // F#5
                (0.340, 830.61, 0.24),   // G#5
                (0.425, 987.77, 0.24),   // B5
                (0.510, 1_174.66, 0.28), // D6
            ];
            let mut shimmer_lp = 0.0_f32;
            (
                1.08,
                Box::new(move |t: f32, n: f32| {
                    let mut harp = 0.0_f32;
                    for &(start_s, freq_hz, amp) in &HARP_NOTES {
                        let u = t - start_s;
                        if u < 0.0 {
                            continue;
                        }
                        let env = (u / 0.012).min(1.0) * (-u * 3.8).exp();
                        let fund = (u * freq_hz * std::f32::consts::TAU).sin();
                        let oct = (u * freq_hz * 2.0 * std::f32::consts::TAU).sin() * 0.28;
                        let detune = (u * freq_hz * 1.005 * std::f32::consts::TAU).sin() * 0.34;
                        let sparkle = (u * freq_hz * 3.0 * std::f32::consts::TAU).sin()
                            * 0.12
                            * (-u * 9.0).exp();
                        harp += (fund * 0.62 + detune + oct + sparkle) * env * amp;
                    }
                    shimmer_lp += (n - shimmer_lp) * 0.12;
                    let breath = (n - shimmer_lp)
                        * ((t - 0.15).max(0.0) / 0.22).min(1.0)
                        * (-((t - 0.25).max(0.0)) * 3.4).exp()
                        * 0.07;
                    let tail = ((1.08 - t) / 0.16).clamp(0.0, 1.0);
                    ((harp + breath) * 0.95).tanh() * tail * 0.88
                }),
            )
        }
        SfxKind::RelicPickup => {
            // Bright crystalline dual-bell fanfare with radiant upper harmonic ring.
            const BELL_HITS: [(f32, f32, f32); 5] = [
                (0.000, 523.25, 0.30),   // C5
                (0.085, 783.99, 0.32),   // G5
                (0.170, 1_046.50, 0.36), // C6
                (0.255, 1_318.51, 0.34), // E6
                (0.320, 1_567.98, 0.28), // G6 crown bell
            ];
            (
                0.90,
                Box::new(move |t: f32, _| {
                    let mut sum = 0.0_f32;
                    for &(start_s, freq_hz, amp) in &BELL_HITS {
                        let u = t - start_s;
                        if u < 0.0 {
                            continue;
                        }
                        let env = (u / 0.004).min(1.0) * (-u * 5.2).exp();
                        let bell_a = (u * freq_hz * std::f32::consts::TAU).sin() * 0.62
                            + (u * freq_hz * 2.0 * std::f32::consts::TAU).sin() * 0.28
                            + (u * freq_hz * 2.756 * std::f32::consts::TAU).sin() * 0.18
                            + (u * freq_hz * 4.07 * std::f32::consts::TAU).sin()
                                * 0.09
                                * (-u * 12.0).exp();
                        let bell_b = (u * freq_hz * 1.006 * std::f32::consts::TAU).sin() * 0.42
                            + (u * freq_hz * 2.011 * std::f32::consts::TAU).sin() * 0.18;
                        sum += (bell_a + bell_b) * env * amp;
                    }
                    let tail = ((0.90 - t) / 0.14).clamp(0.0, 1.0);
                    (sum * 0.88).tanh() * tail * 0.90
                }),
            )
        }
        SfxKind::WaterDive => {
            // Rich bubbly plunge sub-thump + muffling low-pass splash + rising bubble tail.
            let mut sub_phase = 0.0_f32;
            let mut lp = 0.0_f32;
            const BUBBLES: [(f32, f32, f32, f32); 5] = [
                (0.10, 0.085, 280.0, 520.0),
                (0.17, 0.075, 360.0, 660.0),
                (0.24, 0.090, 310.0, 620.0),
                (0.32, 0.070, 440.0, 780.0),
                (0.41, 0.085, 510.0, 890.0),
            ];
            (
                0.56,
                Box::new(move |t: f32, n: f32| {
                    let u = (t / 0.56).clamp(0.0, 1.0);
                    let sub_hz = 46.0 + 115.0 * (-t * 11.5).exp();
                    sub_phase =
                        (sub_phase + sub_hz * dt * std::f32::consts::TAU) % std::f32::consts::TAU;
                    let sub = sub_phase.sin() * (-t * 7.0).exp() * 0.68;

                    let cutoff = 0.05 + 0.24 * (1.0 - u).powf(1.5);
                    lp += (n - lp) * cutoff;
                    let wash = lp * (t / 0.015).min(1.0) * (-t * 4.8).exp() * 0.90;

                    let mut bub = 0.0_f32;
                    for &(start_s, dur_s, f0, f1) in &BUBBLES {
                        let bu = t - start_s;
                        if bu < 0.0 || bu > dur_s {
                            continue;
                        }
                        let frac = bu / dur_s;
                        let freq = f0 + (f1 - f0) * frac.powf(1.4);
                        let env = (frac / 0.16).min(1.0) * (1.0 - frac).powf(1.1);
                        bub += (bu * freq * std::f32::consts::TAU).sin() * env * 0.28;
                    }
                    let tail = ((0.56 - t) / 0.06).clamp(0.0, 1.0);
                    ((sub + wash + bub) * 0.95).tanh() * tail * 0.88
                }),
            )
        }
        SfxKind::WaterBreach => {
            // Bright crisp upward dolphin splash-burst whoosh + sparkling droplet spray.
            let mut lp_hi = 0.0_f32;
            let mut lp_lo = 0.0_f32;
            let mut pop_phase = 0.0_f32;
            (
                0.44,
                Box::new(move |t: f32, n: f32| {
                    let u = (t / 0.44).clamp(0.0, 1.0);
                    lp_hi += (n - lp_hi) * (0.28 + 0.22 * (1.0 - u));
                    lp_lo += (n - lp_lo) * 0.06;
                    let spray =
                        (lp_hi - lp_lo * 0.55) * (t / 0.018).min(1.0) * (-t * 5.8).exp() * 0.92;
                    let pop_hz = 220.0 + 620.0 * (u * 2.4).min(1.0).powf(0.8);
                    pop_phase =
                        (pop_phase + pop_hz * dt * std::f32::consts::TAU) % std::f32::consts::TAU;
                    let pop = pop_phase.sin() * (t / 0.01).min(1.0) * (-t * 14.0).exp() * 0.34;
                    let tail = ((0.44 - t) / 0.05).clamp(0.0, 1.0);
                    ((spray + pop) * 0.95).tanh() * tail * 0.88
                }),
            )
        }
        SfxKind::WaterBubble => {
            // Playful resonant underwater bloop-bloop chord.
            const BLOOPS: [(f32, f32, f32, f32); 3] = [
                (0.00, 0.11, 310.0, 620.0),
                (0.085, 0.12, 415.0, 810.0),
                (0.18, 0.11, 520.0, 990.0),
            ];
            (
                0.34,
                Box::new(move |t: f32, _| {
                    let mut sum = 0.0_f32;
                    for &(start_s, dur_s, f0, f1) in &BLOOPS {
                        let u = t - start_s;
                        if u < 0.0 || u > dur_s {
                            continue;
                        }
                        let frac = u / dur_s;
                        let freq = f0 + (f1 - f0) * frac.powf(1.65);
                        let env = (frac / 0.14).min(1.0) * (1.0 - frac).powf(1.25);
                        sum += ((u * freq * std::f32::consts::TAU).sin()
                            + 0.28 * (u * freq * 1.5 * std::f32::consts::TAU).sin())
                            * env
                            * 0.42;
                    }
                    let tail = ((0.34 - t) / 0.03).clamp(0.0, 1.0);
                    (sum * 1.05).tanh() * tail * 0.82
                }),
            )
        }
        SfxKind::SwimStroke => {
            // Soft muffled hydro-paddle swoosh.
            let mut lp_fast = 0.0_f32;
            let mut lp_slow = 0.0_f32;
            (
                0.26,
                Box::new(move |t: f32, n: f32| {
                    let u = (t / 0.26).clamp(0.0, 1.0);
                    let arch = (u * std::f32::consts::PI).sin().powf(1.2);
                    lp_fast += (n - lp_fast) * (0.09 + 0.14 * arch);
                    lp_slow += (n - lp_slow) * 0.025;
                    let whoosh = (lp_fast - lp_slow * 0.6) * arch * 1.25;
                    let bubble =
                        (t * (280.0 + 180.0 * u) * std::f32::consts::TAU).sin() * arch * 0.12;
                    (whoosh + bubble).clamp(-0.9, 0.9) * 0.72
                }),
            )
        }
        SfxKind::ElectricZap => {
            // Crackling chain-lightning arc buzz with stepped high-voltage spark jumps.
            let mut arc_phase = 0.0_f32;
            let mut buzz_phase = 0.0_f32;
            let mut lp = 0.0_f32;
            const ARC_STEPS_HZ: [f32; 8] = [
                2_640.0, 1_180.0, 3_210.0, 1_540.0, 2_890.0, 960.0, 3_480.0, 1_320.0,
            ];
            (
                0.42,
                Box::new(move |t: f32, n: f32| {
                    lp += (n - lp) * 0.26;
                    let hp_crackle = n - lp;
                    let step_idx = ((t * 48.0) as usize) % ARC_STEPS_HZ.len();
                    let arc_hz =
                        ARC_STEPS_HZ[step_idx] + 320.0 * (t * 92.0 * std::f32::consts::TAU).sin();
                    arc_phase =
                        (arc_phase + arc_hz * dt * std::f32::consts::TAU) % std::f32::consts::TAU;
                    buzz_phase =
                        (buzz_phase + 120.0 * dt * std::f32::consts::TAU) % std::f32::consts::TAU;
                    let buzz = buzz_phase.sin() * 0.45
                        + (buzz_phase * 2.0).sin() * 0.35
                        + (buzz_phase * 3.0).sin() * 0.25
                        + (buzz_phase * 5.0).sin() * 0.18;
                    let gate = ((t * 74.0).sin().abs().powf(3.0) + 0.24).min(1.0);
                    let spark = (arc_phase.sin() * 0.55 + hp_crackle * 0.88) * gate;
                    let env = (t / 0.004).min(1.0)
                        * (-t * 4.2).exp()
                        * ((0.42 - t) / 0.05).clamp(0.0, 1.0);
                    ((spark + buzz * 0.52) * 1.15).tanh() * env * 0.86
                }),
            )
        }
        SfxKind::ChickenStampede => {
            // Rapid frantic multi-chicken cluck chorus + fluttering feather rush.
            let mut lp = 0.0_f32;
            const CLUCKS: [(f32, f32, f32, f32); 9] = [
                (0.000, 0.068, 980.0, 0.50),
                (0.048, 0.062, 1_190.0, 0.46),
                (0.095, 0.070, 840.0, 0.48),
                (0.155, 0.064, 1_280.0, 0.44),
                (0.210, 0.066, 920.0, 0.48),
                (0.268, 0.060, 1_110.0, 0.44),
                (0.325, 0.068, 1_340.0, 0.42),
                (0.390, 0.065, 880.0, 0.40),
                (0.455, 0.072, 1_060.0, 0.36),
            ];
            (
                0.58,
                Box::new(move |t: f32, n: f32| {
                    lp += (n - lp) * 0.22;
                    let mut chorus = 0.0_f32;
                    for &(start_s, dur_s, start_hz, amp) in &CLUCKS {
                        let u = t - start_s;
                        if u < 0.0 || u > dur_s {
                            continue;
                        }
                        let frac = u / dur_s;
                        let freq_hz = (start_hz - frac * 540.0).max(310.0);
                        let env = (frac / 0.14).min(1.0) * (1.0 - frac).powf(1.2);
                        let sq = (u * freq_hz * std::f32::consts::TAU).sin() * 0.68
                            + (u * freq_hz * 2.02 * std::f32::consts::TAU).sin() * 0.34
                            + (u * freq_hz * 3.05 * std::f32::consts::TAU).sin() * 0.16;
                        chorus += sq * env * amp;
                    }
                    let flap_mod = 0.5 + 0.5 * (t * 21.0 * std::f32::consts::TAU).sin().abs();
                    let rustle = lp * flap_mod * (t / 0.03).min(1.0) * 0.26;
                    let tail = ((0.58 - t) / 0.06).clamp(0.0, 1.0);
                    ((chorus + rustle) * 0.92).tanh() * tail * 0.86
                }),
            )
        }
        SfxKind::PinataBurst => {
            // Papery cardboard crack-burst + tumbling candy-wrapper rattle chime cascade.
            let mut lp = 0.0_f32;
            const CANDY_CHIMES: [(f32, f32, f32); 9] = [
                (0.055, 1_567.98, 0.34),
                (0.095, 2_093.00, 0.32),
                (0.138, 1_760.00, 0.30),
                (0.182, 2_637.02, 0.30),
                (0.226, 2_349.32, 0.28),
                (0.275, 3_135.96, 0.26),
                (0.328, 2_793.83, 0.24),
                (0.385, 3_520.00, 0.20),
                (0.445, 4_186.01, 0.16),
            ];
            (
                0.56,
                Box::new(move |t: f32, n: f32| {
                    lp += (n - lp) * 0.35;
                    let crack = if t < 0.085 {
                        let env = (t / 0.003).min(1.0) * (-t * 32.0).exp();
                        let pop_hz = 165.0 + 260.0 * (-t * 28.0).exp();
                        let shell = (t * pop_hz * std::f32::consts::TAU).sin() * 0.52;
                        let tear = (n - lp * 0.45) * 0.95;
                        (shell + tear) * env * 0.92
                    } else {
                        0.0
                    };
                    let mut candy = 0.0_f32;
                    for &(start_s, freq_hz, amp) in &CANDY_CHIMES {
                        let u = t - start_s;
                        if u < 0.0 || u > 0.18 {
                            continue;
                        }
                        let env = (u / 0.003).min(1.0) * (-u * 21.0).exp();
                        let chime = (u * freq_hz * std::f32::consts::TAU).sin() * 0.68
                            + (u * freq_hz * 2.0 * std::f32::consts::TAU).sin() * 0.24;
                        let wrapper = if u < 0.015 {
                            (n - lp) * (1.0 - u / 0.015) * 0.35
                        } else {
                            0.0
                        };
                        candy += (chime + wrapper) * env * amp;
                    }
                    let tail = ((0.56 - t) / 0.06).clamp(0.0, 1.0);
                    ((crack + candy) * 0.95).tanh() * tail * 0.88
                }),
            )
        }
        SfxKind::TrainWhistle => {
            // Classic wooden 2-tone steam-train *CHOO-CHOO!* whistle chord.
            let mut breath_lp = 0.0_f32;
            (
                0.64,
                Box::new(move |t: f32, n: f32| {
                    breath_lp += (n - breath_lp) * 0.22;
                    let choo = |start_s: f32, dur_s: f32, pitch_mult: f32| -> f32 {
                        let u = t - start_s;
                        if u < 0.0 || u > dur_s {
                            return 0.0;
                        }
                        let frac = u / dur_s;
                        let attack = (u / 0.022).min(1.0);
                        let release = ((dur_s - u) / 0.055).clamp(0.0, 1.0);
                        let env = attack * release;
                        let scoop = 1.0 - 0.035 * (-u * 28.0).exp() - 0.025 * frac.powf(2.4);
                        let m = pitch_mult * scoop;
                        // Warm wooden 4-chamber minor-6th train chord (A4, C#5, E5, F#5).
                        let c1 = (u * 440.00 * m * std::f32::consts::TAU).sin() * 0.42;
                        let c2 = (u * 554.37 * m * std::f32::consts::TAU).sin() * 0.34;
                        let c3 = (u * 659.25 * m * std::f32::consts::TAU).sin() * 0.26;
                        let c4 = (u * 739.99 * m * std::f32::consts::TAU).sin() * 0.16;
                        let chiff = (n - breath_lp) * 0.14;
                        ((c1 + c2 + c3 + c4) * 0.88 + chiff) * env
                    };
                    let s1 = choo(0.00, 0.22, 1.00);
                    let s2 = choo(0.26, 0.36, 1.03);
                    ((s1 + s2) * 1.05).tanh() * 0.82
                }),
            )
        }
        SfxKind::BeeBuzz => {
            // Wobbly angry cartoon bee swarm buzz with detuned swooping FM wing tones.
            let mut phase_a = 0.0_f32;
            let mut phase_b = 0.0_f32;
            let mut phase_c = 0.0_f32;
            (
                0.52,
                Box::new(move |t: f32, _| {
                    let swoop = (t * 6.5 * std::f32::consts::TAU).sin() * 24.0
                        + (t * 14.5 * std::f32::consts::TAU).cos() * 11.0;
                    let hz_a = 196.0 + swoop;
                    let hz_b = 219.0 - swoop * 0.72;
                    let hz_c = 247.0 + swoop * 0.45;
                    phase_a = (phase_a + hz_a * dt * std::f32::consts::TAU) % std::f32::consts::TAU;
                    phase_b = (phase_b + hz_b * dt * std::f32::consts::TAU) % std::f32::consts::TAU;
                    phase_c = (phase_c + hz_c * dt * std::f32::consts::TAU) % std::f32::consts::TAU;
                    let sawish = |ph: f32| {
                        ph.sin() * 0.55
                            + (ph * 2.0).sin() * 0.42
                            + (ph * 3.0).sin() * 0.32
                            + (ph * 4.0).sin() * 0.22
                            + (ph * 5.0).sin() * 0.14
                    };
                    let swarm =
                        sawish(phase_a) * 0.42 + sawish(phase_b) * 0.36 + sawish(phase_c) * 0.28;
                    let doppler = 0.72 + 0.28 * (t * 5.2 * std::f32::consts::TAU).sin();
                    let env = (t / 0.03).min(1.0) * ((0.52 - t) / 0.09).clamp(0.0, 1.0);
                    (swarm * 0.85).tanh() * doppler * env * 0.78
                }),
            )
        }
        SfxKind::UfoBeam => {
            // Warbling retro sci-fi theremin tractor-beam hum with shimmering ring modulation.
            let mut theremin_phase = 0.0_f32;
            let mut sub_phase = 0.0_f32;
            (
                0.60,
                Box::new(move |t: f32, _| {
                    let u = (t / 0.60).clamp(0.0, 1.0);
                    let arch = (u * std::f32::consts::PI).sin();
                    let vibrato = (t * 9.6 * std::f32::consts::TAU).sin() * 68.0;
                    let freq_hz = 520.0 + 380.0 * arch + vibrato;
                    theremin_phase = (theremin_phase + freq_hz * dt * std::f32::consts::TAU)
                        % std::f32::consts::TAU;
                    let sub_hz = 116.0 + 28.0 * arch;
                    sub_phase =
                        (sub_phase + sub_hz * dt * std::f32::consts::TAU) % std::f32::consts::TAU;
                    let ring = 0.74 + 0.26 * (t * 19.2 * std::f32::consts::TAU).cos();
                    let tone = theremin_phase.sin() * 0.56
                        + (theremin_phase * 2.0).sin() * 0.16
                        + sub_phase.sin() * 0.34
                        + (sub_phase * 3.0).sin() * 0.14;
                    let env = (t / 0.04).min(1.0) * ((0.60 - t) / 0.12).clamp(0.0, 1.0);
                    (tone * 0.95).tanh() * ring * env * 0.80
                }),
            )
        }
        SfxKind::PieSplat => {
            // Juicy wet cartoon whipped-cream *SPLAT!* with creamy slap + sticky squelches.
            let mut thump_phase = 0.0_f32;
            let mut lp_fast = 0.0_f32;
            let mut lp_slow = 0.0_f32;
            const SQUELCHES: [(f32, f32, f32, f32); 4] = [
                (0.025, 0.065, 210.0, 480.0),
                (0.075, 0.070, 340.0, 175.0),
                (0.135, 0.075, 250.0, 560.0),
                (0.205, 0.080, 420.0, 190.0),
            ];
            (
                0.38,
                Box::new(move |t: f32, n: f32| {
                    let thump_hz = 54.0 + 135.0 * (-t * 22.0).exp();
                    thump_phase = (thump_phase + thump_hz * dt * std::f32::consts::TAU)
                        % std::f32::consts::TAU;
                    let thump = thump_phase.sin() * (-t * 15.0).exp() * 0.65;

                    let wet_env = (t / 0.006).min(1.0) * (-t * 11.5).exp();
                    lp_fast += (n - lp_fast) * (0.18 + 0.34 * wet_env);
                    lp_slow += (n - lp_slow) * 0.045;
                    let slap = (lp_fast - lp_slow * 0.65) * wet_env * 1.15;

                    let mut squelch = 0.0_f32;
                    for &(start_s, dur_s, f0, f1) in &SQUELCHES {
                        let u = t - start_s;
                        if u < 0.0 || u > dur_s {
                            continue;
                        }
                        let frac = u / dur_s;
                        let freq = f0 + (f1 - f0) * frac.powf(1.3);
                        let env = (frac / 0.16).min(1.0) * (1.0 - frac).powf(1.1);
                        squelch += (u * freq * std::f32::consts::TAU).sin() * env * 0.34;
                    }
                    let tail = ((0.38 - t) / 0.04).clamp(0.0, 1.0);
                    ((thump + slap + squelch) * 0.92).tanh() * tail * 0.88
                }),
            )
        }
        SfxKind::RubberSquawk => {
            // Hilarious squeaky agonized rubber-chicken *BWWAAAAK!* reed wail.
            let mut phase = 0.0_f32;
            let mut lp = 0.0_f32;
            (
                0.62,
                Box::new(move |t: f32, n: f32| {
                    lp += (n - lp) * 0.20;
                    let u = (t / 0.62).clamp(0.0, 1.0);
                    let choke = (t * 27.0 * std::f32::consts::TAU).sin() * 34.0;
                    let freq_hz = if t < 0.085 {
                        // Brief pinched rubber inhale squeak.
                        let f = t / 0.085;
                        460.0 + 340.0 * f
                    } else {
                        // Long agonized descending nasal squawk!
                        let f = ((t - 0.085) / 0.535).clamp(0.0, 1.0);
                        (690.0 - 385.0 * f.powf(0.85) + choke * (1.0 - 0.35 * f)).max(210.0)
                    };
                    phase = (phase + freq_hz * dt * std::f32::consts::TAU) % std::f32::consts::TAU;
                    // Nasal rubber-reed harmonic stack (strong 2nd/3rd/5th formants).
                    let reed = phase.sin() * 0.42
                        + (phase * 2.0).sin() * 0.64
                        + (phase * 3.0).sin() * 0.56
                        + (phase * 4.0).sin() * 0.28
                        + (phase * 5.0).sin() * 0.34
                        + (phase * 6.0).sin() * 0.16;
                    let honk_env = if t < 0.085 {
                        (t / 0.012).min(1.0) * 0.68
                    } else {
                        ((t - 0.085) / 0.018).min(1.0)
                            * ((0.62 - t) / 0.11).clamp(0.0, 1.0)
                            * (1.0 - 0.15 * u)
                    };
                    let air = (n - lp) * 0.14 * honk_env;
                    ((reed * 0.92).tanh() + air) * honk_env * 0.86
                }),
            )
        }
        SfxKind::AirhornCheer => {
            // Stadium jumbotron MLG-style triple-jab airhorn blast!
            let mut ph_a = 0.0_f32;
            let mut ph_b = 0.0_f32;
            let mut ph_c = 0.0_f32;
            (
                0.58,
                Box::new(move |t: f32, _| {
                    let blast_env = |start_s: f32, dur_s: f32| -> f32 {
                        let u = t - start_s;
                        if u < 0.0 || u > dur_s {
                            return 0.0;
                        }
                        (u / 0.008).min(1.0) * ((dur_s - u) / 0.022).clamp(0.0, 1.0)
                    };
                    let gate =
                        blast_env(0.00, 0.105) + blast_env(0.125, 0.105) + blast_env(0.250, 0.320);
                    let droop = if t > 0.44 {
                        ((t - 0.44) / 0.14).clamp(0.0, 1.0) * 14.0
                    } else {
                        0.0
                    };
                    ph_a = (ph_a + (466.16 - droop) * dt * std::f32::consts::TAU)
                        % std::f32::consts::TAU;
                    ph_b = (ph_b + (470.80 - droop) * dt * std::f32::consts::TAU)
                        % std::f32::consts::TAU;
                    ph_c = (ph_c + (587.33 - droop * 1.2) * dt * std::f32::consts::TAU)
                        % std::f32::consts::TAU;
                    let horn = |ph: f32| {
                        ph.sin() * 0.48
                            + (ph * 2.0).sin() * 0.46
                            + (ph * 3.0).sin() * 0.42
                            + (ph * 4.0).sin() * 0.30
                            + (ph * 5.0).sin() * 0.22
                    };
                    let raw = horn(ph_a) * 0.44 + horn(ph_b) * 0.40 + horn(ph_c) * 0.36;
                    (raw * 1.25).tanh() * gate.min(1.0) * 0.86
                }),
            )
        }
        SfxKind::TongClack => {
            // Crisp double metallic BBQ-tong *CLACK-CLACK!* test clicks.
            let mut lp = 0.0_f32;
            (
                0.34,
                Box::new(move |t: f32, n: f32| {
                    lp += (n - lp) * 0.25;
                    let hp = n - lp;
                    let clack = |start_s: f32, pitch_mult: f32| -> f32 {
                        let u = t - start_s;
                        if u < 0.0 || u > 0.16 {
                            return 0.0;
                        }
                        let snap = if u < 0.012 {
                            hp * (1.0 - u / 0.012) * 0.85
                        } else {
                            0.0
                        };
                        let ring_env = (u / 0.002).min(1.0) * (-u * 29.0).exp();
                        let steel = (u * 1_840.0 * pitch_mult * std::f32::consts::TAU).sin() * 0.50
                            + (u * 2_970.0 * pitch_mult * std::f32::consts::TAU).sin() * 0.36
                            + (u * 4_420.0 * pitch_mult * std::f32::consts::TAU).sin() * 0.24;
                        (snap + steel * ring_env) * 0.88
                    };
                    let tail = ((0.34 - t) / 0.025).clamp(0.0, 1.0);
                    ((clack(0.00, 1.00) + clack(0.145, 1.06)) * 0.95).tanh() * tail * 0.88
                }),
            )
        }
        SfxKind::KaraokeSinging => {
            // Comical auto-tuned warbling ferret diva vocal run up to a vibrato high note!
            let mut phase = 0.0_f32;
            const DIVA_STEPS_HZ: [f32; 5] = [523.25, 659.25, 783.99, 987.77, 1_046.50];
            (
                0.64,
                Box::new(move |t: f32, _| {
                    // Hard-stepped auto-tune staircase on the first half, dramatic vibrato hold on the second.
                    let base_hz = if t < 0.28 {
                        let idx = ((t / 0.28) * 4.0) as usize;
                        DIVA_STEPS_HZ[idx.min(3)]
                    } else {
                        let vib_depth = ((t - 0.28) / 0.12).min(1.0) * 38.0;
                        DIVA_STEPS_HZ[4] + (t * 7.6 * std::f32::consts::TAU).sin() * vib_depth
                    };
                    phase = (phase + base_hz * dt * std::f32::consts::TAU) % std::f32::consts::TAU;
                    let formant_mod = 0.72 + 0.28 * (t * 12.0 * std::f32::consts::TAU).sin();
                    let voice = phase.sin() * 0.58
                        + (phase * 2.0).sin() * 0.44 * formant_mod
                        + (phase * 3.0).sin() * 0.30
                        + (phase * 4.0).sin() * 0.16;
                    let env = (t / 0.015).min(1.0) * ((0.64 - t) / 0.10).clamp(0.0, 1.0);
                    (voice * 0.86).tanh() * env * 0.82
                }),
            )
        }
        SfxKind::ReceiptWhip => {
            // Snappy aerodynamic paper whip-lash *FWIP-CRACK!* with fluttering receipt tail.
            let mut lp_fast = 0.0_f32;
            let mut lp_slow = 0.0_f32;
            let mut swish_phase = 0.0_f32;
            (
                0.34,
                Box::new(move |t: f32, n: f32| {
                    let swish = if t < 0.135 {
                        let u = t / 0.135;
                        lp_fast += (n - lp_fast) * (0.10 + 0.42 * u);
                        lp_slow += (n - lp_slow) * 0.03;
                        let band = (lp_fast - lp_slow * 0.6) * u.powf(1.3) * 1.1;
                        let hz = 320.0 + 1_450.0 * u * u;
                        swish_phase =
                            (swish_phase + hz * dt * std::f32::consts::TAU) % std::f32::consts::TAU;
                        band + swish_phase.sin() * 0.22 * u
                    } else {
                        0.0
                    };
                    let crack = if t >= 0.132 {
                        let u = t - 0.132;
                        let snap = if u < 0.018 {
                            n * (1.0 - u / 0.018).powf(0.6) * 1.35
                        } else {
                            0.0
                        };
                        let flutter_gate = 0.55 + 0.45 * (u * 54.0 * std::f32::consts::TAU).sin();
                        let paper_tail = n * (-u * 20.0).exp() * flutter_gate * 0.45;
                        snap + paper_tail
                    } else {
                        0.0
                    };
                    let tail = ((0.34 - t) / 0.03).clamp(0.0, 1.0);
                    ((swish + crack) * 0.95).tanh() * tail * 0.90
                }),
            )
        }
        SfxKind::BalloonSqueak => {
            // High rubbery helium balloon neck-stretch tie-squeak!
            let mut phase = 0.0_f32;
            (
                0.40,
                Box::new(move |t: f32, _| {
                    let u = (t / 0.40).clamp(0.0, 1.0);
                    let squiggle = (t * 19.0 * std::f32::consts::TAU).sin() * 240.0
                        + (t * 33.0 * std::f32::consts::TAU).cos() * 115.0;
                    let freq_hz = (1_480.0 + 680.0 * (u * std::f32::consts::PI).sin() + squiggle)
                        .clamp(920.0, 2_850.0);
                    phase = (phase + freq_hz * dt * std::f32::consts::TAU) % std::f32::consts::TAU;
                    let rubber = phase.sin() * 0.62
                        + (phase * 2.0).sin() * 0.40
                        + (phase * 3.0).sin() * 0.22;
                    let pinch = 0.68 + 0.32 * (t * 14.0 * std::f32::consts::TAU).sin().abs();
                    let env = (t / 0.014).min(1.0) * ((0.40 - t) / 0.05).clamp(0.0, 1.0);
                    (rubber * 0.88).tanh() * pinch * env * 0.78
                }),
            )
        }
        SfxKind::BubbleWrapPop => {
            // Rapid crackling tactile bubble-wrap multi-pop burst!
            const POPS: [(f32, f32, f32); 8] = [
                (0.000, 940.0, 0.78),
                (0.052, 1_180.0, 0.72),
                (0.098, 820.0, 0.80),
                (0.162, 1_310.0, 0.74),
                (0.212, 990.0, 0.76),
                (0.274, 1_120.0, 0.70),
                (0.328, 870.0, 0.72),
                (0.386, 1_240.0, 0.66),
            ];
            (
                0.46,
                Box::new(move |t: f32, n: f32| {
                    let mut sum = 0.0_f32;
                    for &(start_s, start_hz, amp) in &POPS {
                        let u = t - start_s;
                        if u < 0.0 || u > 0.042 {
                            continue;
                        }
                        let frac = u / 0.042;
                        let freq_hz = start_hz * (1.0 - 0.58 * frac);
                        let env = (u / 0.0015).min(1.0) * (-u * 82.0).exp();
                        let click = if u < 0.005 {
                            n * (1.0 - u / 0.005) * 0.75
                        } else {
                            0.0
                        };
                        let bubble = (u * freq_hz * std::f32::consts::TAU).sin() * 0.72;
                        sum += (bubble + click) * env * amp;
                    }
                    let tail = ((0.46 - t) / 0.025).clamp(0.0, 1.0);
                    (sum * 1.15).tanh() * tail * 0.90
                }),
            )
        }
        SfxKind::PinballDing => synth_pinball_ding(dt),
        SfxKind::DominoClack => synth_domino_clack(),
        SfxKind::CuckooChime => synth_cuckoo_chime(dt),
        SfxKind::MoleDig => synth_mole_dig(dt),
        SfxKind::OrbitalIon => synth_orbital_ion(dt),
        SfxKind::HeliRotor => synth_heli_rotor(dt),
        SfxKind::VolcanoMortar => synth_volcano_mortar(dt),
        SfxKind::AuctionGavel => synth_auction_gavel(),
        SfxKind::TorpedoSonar => synth_torpedo_sonar(dt),
        SfxKind::ArcWelder => synth_arc_welder(dt),
        SfxKind::AnvilClang => synth_anvil_clang(dt),
        SfxKind::ConveyorHum => synth_conveyor_hum(dt),
        SfxKind::ToasterDing => synth_toaster_ding(dt),
        SfxKind::ZiplineZip => synth_zipline_zip(dt),
        SfxKind::PaintballSplat => synth_paintball_splat(dt),
        SfxKind::HotPotatoTick => synth_hot_potato_tick(),
        SfxKind::CoasterLoop => synth_coaster_loop(dt),
        SfxKind::FishingReel => synth_fishing_reel(dt),
        SfxKind::WreckingGong => synth_wrecking_gong(dt),
        SfxKind::BoxingPow => synth_boxing_pow(dt),
        SfxKind::OrchestraHarp => synth_orchestra_harp(),
        SfxKind::SlingshotTwang => synth_slingshot_twang(dt),
        SfxKind::SnowglobeChime => synth_snowglobe_chime(),
        SfxKind::ElevatorDing => synth_elevator_ding(),
        SfxKind::ElevatorDoor => synth_elevator_door(dt),
        SfxKind::ElevatorButton => synth_elevator_button(dt),
    }
}

fn synth_pinball_ding(dt_secs: f32) -> SynthSpec {
    // Bright metallic arcade bumper bell + rising FM arcade ping.
    const DURATION_SECS: f32 = 0.54;
    const BELL_HITS: [(f32, f32, f32); 2] = [
        (0.004, 1_174.66, 0.58), // D6 primary bumper bell
        (0.148, 1_479.98, 0.48), // F#6 second ricochet bell
    ];
    let mut kick_phase = 0.0_f32;
    let mut car_phase = 0.0_f32;
    let mut mod_phase = 0.0_f32;
    (
        DURATION_SECS,
        Box::new(move |t: f32, n: f32| {
            let kick = if t < 0.032 {
                let kick_hz = 92.0 + 115.0 * (-t * 65.0).exp();
                kick_phase = (kick_phase + kick_hz * dt_secs * std::f32::consts::TAU)
                    .rem_euclid(std::f32::consts::TAU);
                let env = (t / 0.002).min(1.0) * (-t * 58.0).exp();
                let click = if t < 0.008 {
                    n * (1.0 - t / 0.008) * 0.45
                } else {
                    0.0
                };
                (kick_phase.sin() * 0.65 + click) * env * 0.72
            } else {
                0.0
            };

            let mut bells = 0.0_f32;
            for &(start_secs, base_hz, amp) in &BELL_HITS {
                let u = t - start_secs;
                if u < 0.0 {
                    continue;
                }
                let env = (u / 0.002).min(1.0) * (-u * 8.6).exp();
                let shimmer_env = (-u * 15.0).exp();
                let tone = (u * base_hz * std::f32::consts::TAU).sin() * 0.58
                    + (u * base_hz * 1.004 * std::f32::consts::TAU).sin() * 0.34
                    + (u * base_hz * 2.0 * std::f32::consts::TAU).sin() * 0.26
                    + (u * base_hz * 2.756 * std::f32::consts::TAU).sin() * 0.22 * shimmer_env
                    + (u * base_hz * 3.62 * std::f32::consts::TAU).sin() * 0.14 * shimmer_env;
                bells += tone * env * amp;
            }

            let fm_ping = if (0.018..0.40).contains(&t) {
                let u = t - 0.018;
                let frac = (u / 0.382).clamp(0.0, 1.0);
                let car_hz = 960.0 + 1_440.0 * frac.powf(1.25);
                let mod_hz = car_hz * 1.414;
                car_phase = (car_phase + car_hz * dt_secs * std::f32::consts::TAU)
                    .rem_euclid(std::f32::consts::TAU);
                mod_phase = (mod_phase + mod_hz * dt_secs * std::f32::consts::TAU)
                    .rem_euclid(std::f32::consts::TAU);
                let mod_idx = 0.35 + 2.8 * (-u * 8.5).exp();
                let env = (u / 0.006).min(1.0) * (-u * 7.2).exp();
                (car_phase + mod_phase.sin() * mod_idx).sin() * env * 0.42
            } else {
                0.0
            };

            let tail = ((DURATION_SECS - t) / 0.045).clamp(0.0, 1.0);
            ((kick + bells + fm_ping) * 0.96).tanh() * tail * 0.88
        }),
    )
}

fn synth_domino_clack() -> SynthSpec {
    // Crisp accelerating hollow ivory wood-tile clack-cascade ending in a mega-tile slap.
    const DURATION_SECS: f32 = 0.62;
    const TILE_HITS: [(f32, f32, f32); 8] = [
        (0.000, 1_320.0, 0.72),
        (0.088, 1_490.0, 0.74),
        (0.166, 1_240.0, 0.76),
        (0.236, 1_610.0, 0.78),
        (0.299, 1_380.0, 0.80),
        (0.356, 1_720.0, 0.82),
        (0.408, 1_450.0, 0.84),
        (0.456, 1_120.0, 0.95),
    ];
    let mut lp = 0.0_f32;
    (
        DURATION_SECS,
        Box::new(move |t: f32, n: f32| {
            lp += (n - lp) * 0.28;
            let hp = n - lp;
            let mut sum = 0.0_f32;
            for &(start_secs, freq_hz, amp) in &TILE_HITS {
                let u = t - start_secs;
                if !(0.0..=0.14).contains(&u) {
                    continue;
                }
                let env = (u / 0.0018).min(1.0) * (-u * 44.0).exp();
                let ivory = (u * freq_hz * std::f32::consts::TAU).sin() * 0.56
                    + (u * freq_hz * 1.63 * std::f32::consts::TAU).sin() * 0.34
                    + (u * freq_hz * 2.48 * std::f32::consts::TAU).sin() * 0.16;
                let wood_body =
                    (u * freq_hz * 0.42 * std::f32::consts::TAU).sin() * (-u * 58.0).exp() * 0.32;
                let click = if u < 0.006 {
                    hp * (1.0 - u / 0.006) * 0.85
                } else {
                    0.0
                };
                sum += ((ivory + wood_body) * env + click) * amp;
            }
            let tail = ((DURATION_SECS - t) / 0.04).clamp(0.0, 1.0);
            (sum * 0.92).tanh() * tail * 0.90
        }),
    )
}

fn synth_cuckoo_chime(dt_secs: f32) -> SynthSpec {
    // Cheerful two-tone Swiss cuckoo whistle (G5 -> E5) framed by a spring door boing.
    const DURATION_SECS: f32 = 0.64;
    const CUCKOO_HI_HZ: f32 = 783.99; // G5
    const CUCKOO_LO_HZ: f32 = 659.25; // E5
    let mut spring_phase = 0.0_f32;
    let mut note1_phase = 0.0_f32;
    let mut note2_phase = 0.0_f32;
    let mut recoil_phase = 0.0_f32;
    let mut lp = 0.0_f32;
    (
        DURATION_SECS,
        Box::new(move |t: f32, n: f32| {
            lp += (n - lp) * 0.24;
            let latch = if t < 0.014 {
                ((t * 1_620.0 * std::f32::consts::TAU).sin() * 0.45 + (n - lp) * 0.55)
                    * (-t * 160.0).exp()
                    * 0.68
            } else {
                0.0
            };

            let pop_spring = if (0.010..0.145).contains(&t) {
                let u = t - 0.010;
                let frac = (u / 0.135).clamp(0.0, 1.0);
                let hz = (210.0
                    + 185.0 * frac
                    + 78.0 * (-u * 13.0).exp() * (u * 24.0 * std::f32::consts::TAU).sin())
                .max(100.0);
                spring_phase = (spring_phase + hz * dt_secs * std::f32::consts::TAU)
                    .rem_euclid(std::f32::consts::TAU);
                let env = (u / 0.006).min(1.0) * (-u * 14.0).exp();
                (spring_phase.sin() + 0.36 * (spring_phase * 2.0).sin()) * env * 0.48
            } else {
                0.0
            };

            let note1 = if (0.072..0.222).contains(&t) {
                let u = t - 0.072;
                let hz = CUCKOO_HI_HZ * (1.0 - 0.045 * (-u * 48.0).exp());
                note1_phase = (note1_phase + hz * dt_secs * std::f32::consts::TAU)
                    .rem_euclid(std::f32::consts::TAU);
                let env = (u / 0.014).min(1.0) * ((0.150 - u) / 0.032).clamp(0.0, 1.0);
                let flute = note1_phase.sin() * 0.68
                    + (note1_phase * 2.0).sin() * 0.20
                    + (note1_phase * 3.0).sin() * 0.08;
                let chiff = (n - lp) * (-u * 35.0).exp() * 0.16;
                (flute + chiff) * env * 0.80
            } else {
                0.0
            };

            let note2 = if (0.258..0.468).contains(&t) {
                let u = t - 0.258;
                let vibrato = (u * 6.5 * std::f32::consts::TAU).sin() * 5.0;
                let hz = CUCKOO_LO_HZ * (1.0 - 0.035 * (-u * 42.0).exp()) + vibrato;
                note2_phase = (note2_phase + hz * dt_secs * std::f32::consts::TAU)
                    .rem_euclid(std::f32::consts::TAU);
                let env = (u / 0.015).min(1.0) * ((0.210 - u) / 0.045).clamp(0.0, 1.0);
                let flute = note2_phase.sin() * 0.68
                    + (note2_phase * 2.0).sin() * 0.20
                    + (note2_phase * 3.0).sin() * 0.08;
                let chiff = (n - lp) * (-u * 30.0).exp() * 0.14;
                (flute + chiff) * env * 0.82
            } else {
                0.0
            };

            let recoil = if t >= 0.435 {
                let u = t - 0.435;
                let hz = (275.0
                    + 88.0 * (-u * 8.5).exp() * (u * 18.5 * std::f32::consts::TAU).sin())
                .max(110.0);
                recoil_phase = (recoil_phase + hz * dt_secs * std::f32::consts::TAU)
                    .rem_euclid(std::f32::consts::TAU);
                let env = (u / 0.008).min(1.0) * (-u * 8.0).exp();
                (recoil_phase.sin() + 0.34 * (recoil_phase * 2.0).sin()) * env * 0.44
            } else {
                0.0
            };

            let tail = ((DURATION_SECS - t) / 0.04).clamp(0.0, 1.0);
            ((latch + pop_spring + note1 + note2 + recoil) * 0.96).tanh() * tail * 0.88
        }),
    )
}

fn synth_mole_dig(dt_secs: f32) -> SynthSpec {
    // Muffled crunchy subterranean dirt-rumble burst with rhythmic claw scoops.
    const DURATION_SECS: f32 = 0.56;
    const SCOOP_STARTS_SECS: [f32; 4] = [0.000, 0.125, 0.245, 0.365];
    let mut sub_phase = 0.0_f32;
    let mut lp_rumble = 0.0_f32;
    let mut lp_muffle = 0.0_f32;
    let mut lp_gravel = 0.0_f32;
    (
        DURATION_SECS,
        Box::new(move |t: f32, n: f32| {
            let u = (t / DURATION_SECS).clamp(0.0, 1.0);
            let sub_hz =
                (66.0 - 18.0 * u + 8.5 * (t * 14.0 * std::f32::consts::TAU).sin()).max(36.0);
            sub_phase = (sub_phase + sub_hz * dt_secs * std::f32::consts::TAU)
                .rem_euclid(std::f32::consts::TAU);

            lp_rumble += (n - lp_rumble) * 0.095;
            lp_muffle += (lp_rumble - lp_muffle) * 0.16;
            lp_gravel += (n - lp_gravel) * 0.32;
            let gravel_band = lp_gravel - lp_rumble * 0.85;

            let mut scoop_env = 0.0_f32;
            for &start_secs in &SCOOP_STARTS_SECS {
                let su = t - start_secs;
                if !(0.0..=0.125).contains(&su) {
                    continue;
                }
                let frac = su / 0.125;
                let pulse = (frac / 0.18).min(1.0) * (1.0 - frac).max(0.0).powf(1.25);
                scoop_env += pulse;
            }
            let pebble_gate = ((t * 78.0).sin().abs().powf(4.0) + 0.24).min(1.0);
            let env = (t / 0.018).min(1.0) * ((DURATION_SECS - t) / 0.085).clamp(0.0, 1.0);
            let dirt = lp_muffle * 1.35
                + sub_phase.sin() * 0.56
                + gravel_band * scoop_env.min(1.2) * pebble_gate * 0.92;
            (dirt * 0.95).tanh() * env * 0.88
        }),
    )
}

fn synth_orbital_ion(dt_secs: f32) -> SynthSpec {
    // Deep sci-fi satellite charge sweep into resonant orbital sky-beam thunder.
    const DURATION_SECS: f32 = 0.78;
    const CHARGE_END_SECS: f32 = 0.32;
    const BEAM_START_SECS: f32 = 0.295;
    let mut charge_phase = 0.0_f32;
    let mut sub_phase = 0.0_f32;
    let mut beam_phase = 0.0_f32;
    let mut lp_thunder = 0.0_f32;
    let mut lp_hiss = 0.0_f32;
    (
        DURATION_SECS,
        Box::new(move |t: f32, n: f32| {
            lp_thunder += (n - lp_thunder) * 0.11;
            lp_hiss += (n - lp_hiss) * 0.34;

            let charge = if t < CHARGE_END_SECS {
                let frac = (t / CHARGE_END_SECS).clamp(0.0, 1.0);
                let hz = 112.0 + 1_290.0 * frac.powf(2.1);
                charge_phase = (charge_phase + hz * dt_secs * std::f32::consts::TAU)
                    .rem_euclid(std::f32::consts::TAU);
                let env = (frac / 0.12).min(1.0)
                    * ((CHARGE_END_SECS - t) / 0.025).clamp(0.0, 1.0)
                    * (0.45 + 0.55 * frac);
                let sweep = charge_phase.sin() * 0.52
                    + (charge_phase * 2.0).sin() * 0.28
                    + (charge_phase * 3.0).sin() * 0.14;
                let ping = |start_secs: f32, ping_hz: f32| -> f32 {
                    let pu = t - start_secs;
                    if !(0.0..=0.075).contains(&pu) {
                        return 0.0;
                    }
                    (pu * ping_hz * std::f32::consts::TAU).sin() * (-pu * 34.0).exp() * 0.34
                };
                (sweep + (lp_hiss - lp_thunder) * 0.28 * frac) * env * 0.78
                    + ping(0.035, 1_760.0)
                    + ping(0.135, 2_093.0)
            } else {
                0.0
            };

            let beam = if t >= BEAM_START_SECS {
                let u = t - BEAM_START_SECS;
                let sub_hz = 34.0 + 102.0 * (-u * 9.5).exp();
                sub_phase = (sub_phase + sub_hz * dt_secs * std::f32::consts::TAU)
                    .rem_euclid(std::f32::consts::TAU);
                let beam_hz = 84.0 + 28.0 * (-u * 4.0).exp();
                beam_phase = (beam_phase + beam_hz * dt_secs * std::f32::consts::TAU)
                    .rem_euclid(std::f32::consts::TAU);
                let ring = 0.72 + 0.28 * (u * 42.0 * std::f32::consts::TAU).sin();
                let column = (beam_phase.sin() * 0.45
                    + (beam_phase * 1.5).sin() * 0.34
                    + (beam_phase * 3.0).sin() * 0.24)
                    * ring;
                let crackle_gate = ((u * 66.0).sin().abs().powf(3.0) + 0.22).min(1.0);
                let sizzle = (n - lp_hiss) * crackle_gate * (-u * 6.5).exp() * 0.58;
                let env = (u / 0.012).min(1.0) * (-u * 2.8).exp();
                (sub_phase.sin() * 0.85 + lp_thunder * 0.92 + column * 0.64 + sizzle) * env * 0.86
            } else {
                0.0
            };

            let tail = ((DURATION_SECS - t) / 0.075).clamp(0.0, 1.0);
            ((charge + beam) * 0.94).tanh() * tail * 0.92
        }),
    )
}

fn synth_heli_rotor(dt_secs: f32) -> SynthSpec {
    // Rhythmic low-pitched whup-whup chopper blade pulse with subtle rotor turbine hum.
    const DURATION_SECS: f32 = 0.66;
    let mut blade_phase = 0.0_f32;
    let mut thump_phase = 0.0_f32;
    let mut turbine_phase = 0.0_f32;
    let mut lp_mid = 0.0_f32;
    let mut lp_lo = 0.0_f32;
    (
        DURATION_SECS,
        Box::new(move |t: f32, n: f32| {
            let u = (t / DURATION_SECS).clamp(0.0, 1.0);
            let blade_rate_hz = 9.6 + 3.6 * u;
            blade_phase = (blade_phase + blade_rate_hz * dt_secs * std::f32::consts::TAU)
                .rem_euclid(std::f32::consts::TAU);
            let pulse = (0.5 + 0.5 * blade_phase.sin()).clamp(0.0, 1.0).powf(2.4);

            let thump_hz = 46.0 + 30.0 * pulse;
            thump_phase = (thump_phase + thump_hz * dt_secs * std::f32::consts::TAU)
                .rem_euclid(std::f32::consts::TAU);

            let turbine_hz = 420.0 + 165.0 * u;
            turbine_phase = (turbine_phase + turbine_hz * dt_secs * std::f32::consts::TAU)
                .rem_euclid(std::f32::consts::TAU);

            lp_mid += (n - lp_mid) * (0.12 + 0.20 * pulse);
            lp_lo += (n - lp_lo) * 0.032;
            let slap = (lp_mid - lp_lo * 0.62) * (0.28 + 1.35 * pulse);
            let vortex = (thump_phase.sin() * 0.72 + (thump_phase * 2.0).sin() * 0.24)
                * (0.22 + 0.78 * pulse);
            let turbine = (turbine_phase.sin() * 0.14 + (turbine_phase * 2.0).sin() * 0.06)
                * (0.75 + 0.25 * pulse);

            let env = (t / 0.032).min(1.0) * ((DURATION_SECS - t) / 0.095).clamp(0.0, 1.0);
            ((vortex + slap + turbine) * 0.94).tanh() * env * 0.88
        }),
    )
}

fn synth_volcano_mortar(dt_secs: f32) -> SynthSpec {
    // Chunky volcanic mortar thump + viscous bubbling magma glugs & lava crackle.
    const DURATION_SECS: f32 = 0.64;
    const MAGMA_BUBBLES: [(f32, f32, f32, f32); 5] = [
        (0.115, 0.105, 145.0, 325.0),
        (0.205, 0.095, 190.0, 420.0),
        (0.295, 0.110, 158.0, 355.0),
        (0.390, 0.095, 215.0, 465.0),
        (0.475, 0.105, 172.0, 390.0),
    ];
    let mut thump_phase = 0.0_f32;
    let mut lp_boom = 0.0_f32;
    let mut lp_sizzle = 0.0_f32;
    (
        DURATION_SECS,
        Box::new(move |t: f32, n: f32| {
            let thump_hz = 40.0 + 120.0 * (-t * 14.5).exp();
            thump_phase = (thump_phase + thump_hz * dt_secs * std::f32::consts::TAU)
                .rem_euclid(std::f32::consts::TAU);
            lp_boom += (n - lp_boom) * 0.13;
            lp_sizzle += (n - lp_sizzle) * 0.30;

            let boom_env = (t / 0.006).min(1.0) * (-t * 6.8).exp();
            let mortar =
                (thump_phase.sin() * 0.85 + (thump_phase * 2.0).sin() * 0.25 + lp_boom * 0.82)
                    * boom_env
                    * 0.88;

            let mut magma = 0.0_f32;
            for &(start_secs, dur_secs, f0_hz, f1_hz) in &MAGMA_BUBBLES {
                let u = t - start_secs;
                if u < 0.0 || u > dur_secs {
                    continue;
                }
                let frac = (u / dur_secs).clamp(0.0, 1.0);
                let freq_hz = f0_hz + (f1_hz - f0_hz) * frac.powf(1.55);
                let env = (frac / 0.16).min(1.0) * (1.0 - frac).max(0.0).powf(1.15);
                let bloop = (u * freq_hz * std::f32::consts::TAU).sin() * 0.72
                    + (u * freq_hz * 2.0 * std::f32::consts::TAU).sin() * 0.24;
                magma += bloop * env * 0.44;
            }

            let crackle_gate = ((t * 68.0).sin().abs().powf(5.0) + 0.14).min(1.0);
            let crackle_env = ((t - 0.04).max(0.0) / 0.05).min(1.0) * (-t * 3.2).exp();
            let crackle = (n - lp_sizzle) * crackle_gate * crackle_env * 0.56;

            let tail = ((DURATION_SECS - t) / 0.065).clamp(0.0, 1.0);
            ((mortar + magma + crackle) * 0.94).tanh() * tail * 0.90
        }),
    )
}

fn synth_auction_gavel() -> SynthSpec {
    // Sharp hardwood auction gavel double-knock + bright brass "SOLD!" desk bell.
    const DURATION_SECS: f32 = 0.60;
    const GAVEL_HITS: [(f32, f32, f32); 2] = [(0.000, 1.00, 0.84), (0.165, 1.05, 0.94)];
    const BELL_START_SECS: f32 = 0.312;
    const BELL_FUND_HZ: f32 = 1_396.91; // F6
    let mut lp = 0.0_f32;
    (
        DURATION_SECS,
        Box::new(move |t: f32, n: f32| {
            lp += (n - lp) * 0.26;
            let hp = n - lp;

            let mut knocks = 0.0_f32;
            for &(start_secs, pitch_mult, amp) in &GAVEL_HITS {
                let u = t - start_secs;
                if !(0.0..=0.14).contains(&u) {
                    continue;
                }
                let wood_env = (u / 0.002).min(1.0) * (-u * 34.0).exp();
                let block = (u * 380.0 * pitch_mult * std::f32::consts::TAU).sin() * 0.48
                    + (u * 695.0 * pitch_mult * std::f32::consts::TAU).sin() * 0.38
                    + (u * 1_180.0 * pitch_mult * std::f32::consts::TAU).sin() * 0.24;
                let podium = (u * 152.0 * std::f32::consts::TAU).sin() * (-u * 26.0).exp() * 0.42;
                let snap = if u < 0.008 {
                    hp * (1.0 - u / 0.008) * 0.82
                } else {
                    0.0
                };
                knocks += (block * wood_env + podium + snap) * amp;
            }

            let bell = if t >= BELL_START_SECS {
                let u = t - BELL_START_SECS;
                let env = (u / 0.002).min(1.0) * (-u * 7.2).exp();
                let hi_env = (-u * 15.5).exp();
                let striker = if u < 0.005 {
                    hp * (1.0 - u / 0.005) * 0.55
                } else {
                    0.0
                };
                let ring = (u * BELL_FUND_HZ * std::f32::consts::TAU).sin() * 0.56
                    + (u * (BELL_FUND_HZ + 5.6) * std::f32::consts::TAU).sin() * 0.38
                    + (u * BELL_FUND_HZ * 2.756 * std::f32::consts::TAU).sin() * 0.22 * hi_env
                    + (u * BELL_FUND_HZ * 3.95 * std::f32::consts::TAU).sin() * 0.12 * hi_env;
                (ring * env + striker) * 0.86
            } else {
                0.0
            };

            let tail = ((DURATION_SECS - t) / 0.05).clamp(0.0, 1.0);
            ((knocks + bell) * 0.94).tanh() * tail * 0.90
        }),
    )
}

fn synth_torpedo_sonar(dt_secs: f32) -> SynthSpec {
    // Classic submarine active sonar PING! (+ faint ocean echo) into bubbly hydro launch.
    const DURATION_SECS: f32 = 0.70;
    const SONAR_HZ: f32 = 1_318.51; // E6
    const LAUNCH_START_SECS: f32 = 0.205;
    const PROP_BUBBLES: [(f32, f32, f32, f32); 6] = [
        (0.245, 0.085, 320.0, 680.0),
        (0.305, 0.080, 410.0, 820.0),
        (0.365, 0.075, 360.0, 760.0),
        (0.425, 0.080, 480.0, 920.0),
        (0.490, 0.075, 430.0, 870.0),
        (0.555, 0.085, 520.0, 1_020.0),
    ];
    let mut sub_phase = 0.0_f32;
    let mut lp_fast = 0.0_f32;
    let mut lp_slow = 0.0_f32;
    (
        DURATION_SECS,
        Box::new(move |t: f32, n: f32| {
            let sonar_ping = |start_secs: f32, amp: f32| -> f32 {
                let u = t - start_secs;
                if u < 0.0 {
                    return 0.0;
                }
                let env = (u / 0.004).min(1.0) * (-u * 7.8).exp();
                let ping = (u * SONAR_HZ * std::f32::consts::TAU).sin() * 0.72
                    + (u * (SONAR_HZ + 4.8) * std::f32::consts::TAU).sin() * 0.30
                    + (u * SONAR_HZ * 2.0 * std::f32::consts::TAU).sin() * 0.18 * (-u * 38.0).exp();
                ping * env * amp
            };
            let sonar = sonar_ping(0.000, 0.78) + sonar_ping(0.170, 0.26);

            let hydro = if t >= LAUNCH_START_SECS {
                let u = t - LAUNCH_START_SECS;
                let sub_hz = 54.0 + 76.0 * (-u * 13.0).exp();
                sub_phase = (sub_phase + sub_hz * dt_secs * std::f32::consts::TAU)
                    .rem_euclid(std::f32::consts::TAU);
                let thump = sub_phase.sin() * (u / 0.008).min(1.0) * (-u * 9.5).exp() * 0.62;

                let rush_env = (u / 0.025).min(1.0) * (-u * 3.8).exp();
                lp_fast += (n - lp_fast) * (0.14 + 0.18 * rush_env);
                lp_slow += (n - lp_slow) * 0.032;
                let rush = (lp_fast - lp_slow * 0.62) * rush_env * 0.96;

                let mut bubbles = 0.0_f32;
                for &(start_secs, dur_secs, f0_hz, f1_hz) in &PROP_BUBBLES {
                    let bu = t - start_secs;
                    if bu < 0.0 || bu > dur_secs {
                        continue;
                    }
                    let frac = (bu / dur_secs).clamp(0.0, 1.0);
                    let freq_hz = f0_hz + (f1_hz - f0_hz) * frac.powf(1.5);
                    let env = (frac / 0.14).min(1.0) * (1.0 - frac).max(0.0).powf(1.2);
                    bubbles += (bu * freq_hz * std::f32::consts::TAU).sin() * env * 0.30;
                }
                thump + rush + bubbles
            } else {
                0.0
            };

            let tail = ((DURATION_SECS - t) / 0.055).clamp(0.0, 1.0);
            ((sonar + hydro) * 0.94).tanh() * tail * 0.88
        }),
    )
}

fn synth_arc_welder(dt_secs: f32) -> SynthSpec {
    // Crackling high-voltage plasma weld sizzle-spark + transformer hum.
    const DURATION_SECS: f32 = 0.56;
    const WELD_HUM_HZ: f32 = 120.0;
    const ARC_DART_HZ: [f32; 9] = [
        2_420.0, 3_680.0, 1_890.0, 4_120.0, 2_760.0, 3_340.0, 1_650.0, 4_480.0, 2_980.0,
    ];
    let mut hum_phase = 0.0_f32;
    let mut arc_phase = 0.0_f32;
    let mut lp = 0.0_f32;
    (
        DURATION_SECS,
        Box::new(move |t: f32, n: f32| {
            lp += (n - lp) * 0.24;
            let hp_sizzle = n - lp;

            hum_phase = (hum_phase + WELD_HUM_HZ * dt_secs * std::f32::consts::TAU)
                .rem_euclid(std::f32::consts::TAU);
            let hum = hum_phase.sin() * 0.42
                + (hum_phase * 2.0).sin() * 0.36
                + (hum_phase * 3.0).sin() * 0.26
                + (hum_phase * 5.0).sin() * 0.18;

            let idx = ((t * 56.0) as usize) % ARC_DART_HZ.len();
            let arc_hz = ARC_DART_HZ[idx] + 280.0 * (t * 114.0 * std::f32::consts::TAU).sin();
            arc_phase = (arc_phase + arc_hz * dt_secs * std::f32::consts::TAU)
                .rem_euclid(std::f32::consts::TAU);

            // Irregular dual-rate plasma sputter gate for authentic welding spit/crackle.
            let raw_gate = ((t * 83.0).sin() * (t * 137.0).cos()).abs();
            let sputter = (raw_gate.powf(1.4) + 0.18).min(1.0);
            let spark_ping = ((t * 4_320.0 * std::f32::consts::TAU).sin() * 0.22
                + (t * 5_180.0 * std::f32::consts::TAU).sin() * 0.16)
                * raw_gate.powf(3.0);

            let plasma = (hp_sizzle * 0.96 + arc_phase.sin() * 0.44 + spark_ping) * sputter;
            let env = (t / 0.008).min(1.0) * ((DURATION_SECS - t) / 0.06).clamp(0.0, 1.0);
            ((plasma + hum * 0.56) * 1.12).tanh() * env * 0.86
        }),
    )
}

fn synth_anvil_clang(dt_secs: f32) -> SynthSpec {
    // Descending cartoon fall whistle into resounding forged-steel anvil CLANG!
    const DURATION_SECS: f32 = 0.72;
    const IMPACT_SECS: f32 = 0.232;
    const ANVIL_MODES: [(f32, f32, f32); 7] = [
        (587.33, 0.46, 4.2),
        (591.90, 0.30, 4.4),
        (942.00, 0.34, 5.5),
        (1_485.00, 0.28, 7.2),
        (2_190.00, 0.22, 9.8),
        (3_040.00, 0.16, 13.5),
        (4_110.00, 0.12, 18.0),
    ];
    let mut whistle_phase = 0.0_f32;
    let mut thud_phase = 0.0_f32;
    let mut lp = 0.0_f32;
    (
        DURATION_SECS,
        Box::new(move |t: f32, n: f32| {
            lp += (n - lp) * 0.26;
            let whistle = if t < IMPACT_SECS + 0.01 {
                let frac = (t / IMPACT_SECS).clamp(0.0, 1.0);
                let hz = 450.0 + 1_520.0 * (1.0 - frac).max(0.0).powf(1.45);
                whistle_phase = (whistle_phase + hz * dt_secs * std::f32::consts::TAU)
                    .rem_euclid(std::f32::consts::TAU);
                let env = (t / 0.015).min(1.0) * ((IMPACT_SECS + 0.01 - t) / 0.016).clamp(0.0, 1.0);
                (whistle_phase.sin() * 0.62 + (whistle_phase * 2.0).sin() * 0.12 + (n - lp) * 0.06)
                    * env
                    * 0.68
            } else {
                0.0
            };

            let clang = if t >= IMPACT_SECS {
                let u = t - IMPACT_SECS;
                let thud_hz = 54.0 + 96.0 * (-u * 26.0).exp();
                thud_phase = (thud_phase + thud_hz * dt_secs * std::f32::consts::TAU)
                    .rem_euclid(std::f32::consts::TAU);
                let impact_thud = thud_phase.sin() * (-u * 18.0).exp() * 0.68;
                let crunch = if u < 0.024 {
                    n * (1.0 - u / 0.024) * 0.72
                } else {
                    0.0
                };
                let mut steel = 0.0_f32;
                let attack = (u / 0.002).min(1.0);
                for &(freq_hz, amp, decay) in &ANVIL_MODES {
                    steel += (u * freq_hz * std::f32::consts::TAU).sin()
                        * (-u * decay).exp()
                        * attack
                        * amp;
                }
                impact_thud + crunch + steel
            } else {
                0.0
            };

            let tail = ((DURATION_SECS - t) / 0.075).clamp(0.0, 1.0);
            ((whistle + clang) * 0.94).tanh() * tail * 0.90
        }),
    )
}

fn synth_conveyor_hum(dt_secs: f32) -> SynthSpec {
    // Brisk rhythmic mechanical belt-motor whir + repeating slat-roller clicks.
    const DURATION_SECS: f32 = 0.54;
    const CLICK_PERIOD_SECS: f32 = 0.066;
    let mut motor_phase = 0.0_f32;
    let mut lp_belt = 0.0_f32;
    let mut lp_lo = 0.0_f32;
    (
        DURATION_SECS,
        Box::new(move |t: f32, n: f32| {
            let spin_up = (t / 0.075).min(1.0);
            let motor_hz = 92.0 + 64.0 * spin_up;
            motor_phase = (motor_phase + motor_hz * dt_secs * std::f32::consts::TAU)
                .rem_euclid(std::f32::consts::TAU);
            let whir = motor_phase.sin() * 0.44
                + (motor_phase * 2.0).sin() * 0.34
                + (motor_phase * 3.0).sin() * 0.22
                + (motor_phase * 5.0).sin() * 0.14;

            lp_belt += (n - lp_belt) * 0.22;
            lp_lo += (n - lp_lo) * 0.04;
            let belt_hiss = (lp_belt - lp_lo * 0.7) * 0.52;

            let click_u = t % CLICK_PERIOD_SECS;
            let click = if click_u < 0.022 {
                let c_env = (click_u / 0.0015).min(1.0) * (-click_u * 135.0).exp();
                let tick = (click_u * 1_480.0 * std::f32::consts::TAU).sin() * 0.48
                    + (click_u * 2_620.0 * std::f32::consts::TAU).sin() * 0.34
                    + (n - lp_belt) * 0.52;
                tick * c_env * 0.78
            } else {
                0.0
            };

            let env = (t / 0.02).min(1.0) * ((DURATION_SECS - t) / 0.065).clamp(0.0, 1.0);
            ((whir * 0.68 + belt_hiss + click) * 0.96).tanh() * env * 0.86
        }),
    )
}

fn synth_toaster_ding(dt_secs: f32) -> SynthSpec {
    // Crisp chrome spring lever eject pop + bright breakfast bell DING!
    const DURATION_SECS: f32 = 0.56;
    const DING_START_SECS: f32 = 0.068;
    const DING_FUND_HZ: f32 = 2_093.00; // C7
    let mut spring_phase = 0.0_f32;
    let mut lp = 0.0_f32;
    (
        DURATION_SECS,
        Box::new(move |t: f32, n: f32| {
            lp += (n - lp) * 0.28;
            let hp = n - lp;

            let latch_click = |start_secs: f32, amp: f32| -> f32 {
                let u = t - start_secs;
                if !(0.0..=0.018).contains(&u) {
                    return 0.0;
                }
                let env = (u / 0.0015).min(1.0) * (-u * 165.0).exp();
                ((u * 1_920.0 * std::f32::consts::TAU).sin() * 0.45 + hp * 0.72) * env * amp
            };

            let spring_pop = if t < 0.115 {
                let frac = (t / 0.115).clamp(0.0, 1.0);
                let hz = 210.0 + 610.0 * frac.powf(1.3);
                spring_phase = (spring_phase + hz * dt_secs * std::f32::consts::TAU)
                    .rem_euclid(std::f32::consts::TAU);
                let env = (t / 0.005).min(1.0) * (-t * 24.0).exp();
                (spring_phase.sin() * 0.65 + (spring_phase * 2.0).sin() * 0.25) * env * 0.70
            } else {
                0.0
            };

            let ding = if t >= DING_START_SECS {
                let u = t - DING_START_SECS;
                let env = (u / 0.0018).min(1.0) * (-u * 6.4).exp();
                let hi_env = (-u * 14.0).exp();
                let bell = (u * DING_FUND_HZ * std::f32::consts::TAU).sin() * 0.56
                    + (u * (DING_FUND_HZ + 4.8) * std::f32::consts::TAU).sin() * 0.36
                    + (u * 3_135.96 * std::f32::consts::TAU).sin() * 0.24 * hi_env
                    + (u * 4_186.01 * std::f32::consts::TAU).sin() * 0.18 * hi_env
                    + (u * 5_760.00 * std::f32::consts::TAU).sin() * 0.12 * (-u * 26.0).exp();
                let striker = if u < 0.004 {
                    hp * (1.0 - u / 0.004) * 0.48
                } else {
                    0.0
                };
                (bell * env + striker) * 0.84
            } else {
                0.0
            };

            let tail = ((DURATION_SECS - t) / 0.055).clamp(0.0, 1.0);
            ((latch_click(0.0, 0.78) + latch_click(0.028, 0.58) + spring_pop + ding) * 0.94).tanh()
                * tail
                * 0.88
        }),
    )
}

fn synth_zipline_zip(dt_secs: f32) -> SynthSpec {
    // Singing high-speed steel cable pulley zip-whine + carabiner clip-on.
    const DURATION_SECS: f32 = 0.62;
    let mut zip_phase = 0.0_f32;
    let mut lp_fast = 0.0_f32;
    let mut lp_slow = 0.0_f32;
    (
        DURATION_SECS,
        Box::new(move |t: f32, n: f32| {
            let u = (t / DURATION_SECS).clamp(0.0, 1.0);
            let arch = (u * std::f32::consts::PI).sin().max(0.0).powf(0.85);

            let clip = if t < 0.032 {
                let env = (t / 0.0015).min(1.0) * (-t * 110.0).exp();
                ((t * 2_340.0 * std::f32::consts::TAU).sin() * 0.52
                    + (t * 3_820.0 * std::f32::consts::TAU).sin() * 0.34)
                    * env
                    * 0.76
            } else {
                0.0
            };

            let zip_hz = 610.0 + 1_580.0 * arch;
            zip_phase = (zip_phase + zip_hz * dt_secs * std::f32::consts::TAU)
                .rem_euclid(std::f32::consts::TAU);
            let bearing_ripple = 0.80 + 0.20 * (t * 38.0 * std::f32::consts::TAU).sin();
            let steel_sing = (zip_phase.sin() * 0.52
                + (zip_phase * 1.5).sin() * 0.28
                + (zip_phase * 2.0).sin() * 0.22
                + (zip_phase * 3.02).sin() * 0.12)
                * bearing_ripple;

            lp_fast += (n - lp_fast) * (0.14 + 0.34 * arch);
            lp_slow += (n - lp_slow) * 0.035;
            let wind = (lp_fast - lp_slow * 0.65) * arch * 0.78;

            let env = (t / 0.02).min(1.0) * ((DURATION_SECS - t) / 0.075).clamp(0.0, 1.0);
            ((clip + (steel_sing * 0.74 + wind) * env) * 0.94).tanh() * 0.86
        }),
    )
}

fn synth_paintball_splat(dt_secs: f32) -> SynthSpec {
    // Punchy pneumatic marker THWOP! + juicy wet paint splat droplets.
    const DURATION_SECS: f32 = 0.42;
    const SPLAT_START_SECS: f32 = 0.072;
    const PAINT_DRIPS: [(f32, f32, f32, f32); 5] = [
        (0.088, 0.062, 270.0, 620.0),
        (0.132, 0.068, 460.0, 210.0),
        (0.185, 0.072, 310.0, 740.0),
        (0.242, 0.065, 540.0, 240.0),
        (0.295, 0.070, 390.0, 820.0),
    ];
    let mut pop_phase = 0.0_f32;
    let mut lp_fast = 0.0_f32;
    let mut lp_slow = 0.0_f32;
    (
        DURATION_SECS,
        Box::new(move |t: f32, n: f32| {
            let thwop = if t < 0.095 {
                let pop_hz = 88.0 + 235.0 * (-t * 36.0).exp();
                pop_phase = (pop_phase + pop_hz * dt_secs * std::f32::consts::TAU)
                    .rem_euclid(std::f32::consts::TAU);
                let pop_env = (t / 0.0025).min(1.0) * (-t * 28.0).exp();
                let air_snap = if t < 0.014 {
                    n * (1.0 - t / 0.014) * 0.75
                } else {
                    0.0
                };
                (pop_phase.sin() * 0.82 + (pop_phase * 2.0).sin() * 0.24) * pop_env * 0.86
                    + air_snap
            } else {
                0.0
            };

            let splat = if t >= SPLAT_START_SECS {
                let u = t - SPLAT_START_SECS;
                let wet_env = (u / 0.005).min(1.0) * (-u * 10.5).exp();
                lp_fast += (n - lp_fast) * (0.16 + 0.36 * wet_env);
                lp_slow += (n - lp_slow) * 0.04;
                let splash = (lp_fast - lp_slow * 0.65) * wet_env * 1.18;

                let mut drips = 0.0_f32;
                for &(start_secs, dur_secs, f0_hz, f1_hz) in &PAINT_DRIPS {
                    let du = t - start_secs;
                    if du < 0.0 || du > dur_secs {
                        continue;
                    }
                    let frac = (du / dur_secs).clamp(0.0, 1.0);
                    let hz = f0_hz + (f1_hz - f0_hz) * frac.powf(1.25);
                    let env = (frac / 0.16).min(1.0) * (1.0 - frac).max(0.0).powf(1.1);
                    drips += (du * hz * std::f32::consts::TAU).sin() * env * 0.34;
                }
                splash + drips
            } else {
                0.0
            };

            let tail = ((DURATION_SECS - t) / 0.038).clamp(0.0, 1.0);
            ((thwop + splat) * 0.94).tanh() * tail * 0.90
        }),
    )
}

fn synth_hot_potato_tick() -> SynthSpec {
    // Urgent accelerating rising countdown beep-ticks with ticking fuse sizzle.
    const DURATION_SECS: f32 = 0.62;
    const TICKS: [(f32, f32, f32); 5] = [
        (0.000, 0.080, 783.99),   // G5
        (0.145, 0.076, 880.00),   // A5
        (0.270, 0.072, 1_046.50), // C6
        (0.375, 0.068, 1_244.51), // D#6
        (0.462, 0.132, 1_567.98), // G6 final urgent chirp
    ];
    let mut lp = 0.0_f32;
    (
        DURATION_SECS,
        Box::new(move |t: f32, n: f32| {
            lp += (n - lp) * 0.28;
            let hp = n - lp;

            let mut beeps = 0.0_f32;
            for &(start_secs, dur_secs, freq_hz) in &TICKS {
                let u = t - start_secs;
                if u < 0.0 || u > dur_secs {
                    continue;
                }
                let env = (u / 0.003).min(1.0) * ((dur_secs - u) / 0.012).clamp(0.0, 1.0);
                let tone = (u * freq_hz * std::f32::consts::TAU).sin() * 0.72
                    + (u * freq_hz * 3.0 * std::f32::consts::TAU).sin() * 0.28;
                let mech_tick = if u < 0.006 {
                    hp * (1.0 - u / 0.006) * 0.78
                } else {
                    0.0
                };
                beeps += ((tone * 1.15).tanh() * env * 0.68) + mech_tick;
            }

            let fuse = if t > 0.30 {
                let u = ((t - 0.30) / 0.32).clamp(0.0, 1.0);
                hp * u * 0.24
            } else {
                0.0
            };

            let tail = ((DURATION_SECS - t) / 0.03).clamp(0.0, 1.0);
            ((beeps + fuse) * 0.96).tanh() * tail * 0.88
        }),
    )
}

fn synth_coaster_loop(dt_secs: f32) -> SynthSpec {
    // Clackety coaster chain-lift rail climb into exhilarating whooshing loop-rush.
    const DURATION_SECS: f32 = 0.74;
    const CLACK_TIMES_SECS: [f32; 5] = [0.000, 0.068, 0.132, 0.192, 0.248];
    const RUSH_START_SECS: f32 = 0.255;
    let mut rail_phase = 0.0_f32;
    let mut lp_fast = 0.0_f32;
    let mut lp_slow = 0.0_f32;
    (
        DURATION_SECS,
        Box::new(move |t: f32, n: f32| {
            let mut clacks = 0.0_f32;
            for (idx, &start_secs) in CLACK_TIMES_SECS.iter().enumerate() {
                let u = t - start_secs;
                if !(0.0..=0.045).contains(&u) {
                    continue;
                }
                let pitch = 1.0 + idx as f32 * 0.055;
                let env = (u / 0.002).min(1.0) * (-u * 68.0).exp();
                let metal = (u * 520.0 * pitch * std::f32::consts::TAU).sin() * 0.52
                    + (u * 1_180.0 * pitch * std::f32::consts::TAU).sin() * 0.36
                    + (u * 190.0 * std::f32::consts::TAU).sin() * 0.32;
                let knock = if u < 0.007 {
                    n * (1.0 - u / 0.007) * 0.60
                } else {
                    0.0
                };
                clacks += (metal * env + knock) * 0.78;
            }

            let rush = if t >= RUSH_START_SECS {
                let u = t - RUSH_START_SECS;
                let frac = (u / (DURATION_SECS - RUSH_START_SECS)).clamp(0.0, 1.0);
                let arch = (frac * std::f32::consts::PI).sin().max(0.0).powf(0.9);
                lp_fast += (n - lp_fast) * (0.10 + 0.34 * arch);
                lp_slow += (n - lp_slow) * 0.025;
                let wind = (lp_fast - lp_slow * 0.65) * arch * 1.25;

                let rail_hz = 175.0 + 475.0 * arch.powf(1.1);
                rail_phase = (rail_phase + rail_hz * dt_secs * std::f32::consts::TAU)
                    .rem_euclid(std::f32::consts::TAU);
                let hum = (rail_phase.sin() * 0.48
                    + (rail_phase * 1.5).sin() * 0.24
                    + (rail_phase * 2.0).sin() * 0.18)
                    * arch
                    * 0.62;
                let apex_gleam =
                    (u * 1_568.0 * std::f32::consts::TAU).sin() * arch.powf(3.0) * 0.14;
                wind + hum + apex_gleam
            } else {
                0.0
            };

            let tail = ((DURATION_SECS - t) / 0.065).clamp(0.0, 1.0);
            ((clacks + rush) * 0.92).tanh() * tail * 0.88
        }),
    )
}

fn synth_fishing_reel(dt_secs: f32) -> SynthSpec {
    // Zippy mechanical fishing-reel click-ratchet drag whirr + spinning spool hum.
    const DURATION_SECS: f32 = 0.56;
    let mut click_phase = 0.99_f32;
    let mut click_age_secs = 1.0_f32;
    let mut spool_phase = 0.0_f32;
    let mut line_phase = 0.0_f32;
    let mut lp = 0.0_f32;
    (
        DURATION_SECS,
        Box::new(move |t: f32, n: f32| {
            let u = (t / DURATION_SECS).clamp(0.0, 1.0);
            let arch = (u * std::f32::consts::PI).sin().max(0.0).powf(0.72);
            lp += (n - lp) * 0.30;
            let hp = n - lp;

            let click_rate_hz = 26.0 + 48.0 * arch;
            click_phase += click_rate_hz * dt_secs;
            if click_phase >= 1.0 {
                click_phase -= click_phase.floor();
                click_age_secs = 0.0;
            } else {
                click_age_secs += dt_secs;
            }

            let ratchet = if click_age_secs < 0.0085 {
                let cu = click_age_secs;
                let env = (cu / 0.0008).min(1.0) * (-cu * 360.0).exp();
                let pawl = (cu * 2_250.0 * std::f32::consts::TAU).sin() * 0.54
                    + (cu * 3_680.0 * std::f32::consts::TAU).sin() * 0.36
                    + hp * 0.55;
                pawl * env * 0.92
            } else {
                0.0
            };

            let spool_hz = 290.0 + 470.0 * arch;
            spool_phase = (spool_phase + spool_hz * dt_secs * std::f32::consts::TAU)
                .rem_euclid(std::f32::consts::TAU);
            let line_hz = 1_420.0 + 640.0 * arch;
            line_phase = (line_phase + line_hz * dt_secs * std::f32::consts::TAU)
                .rem_euclid(std::f32::consts::TAU);

            let spool = (spool_phase.sin() * 0.30 + (spool_phase * 2.0).sin() * 0.14) * arch;
            let line = line_phase.sin() * 0.12 * arch;

            let env = (t / 0.014).min(1.0) * ((DURATION_SECS - t) / 0.055).clamp(0.0, 1.0);
            ((ratchet + spool + line) * 0.98).tanh() * env * 0.88
        }),
    )
}

fn synth_wrecking_gong(dt_secs: f32) -> SynthSpec {
    // Heavy swinging iron pendulum whoosh + massive industrial steel gong boom.
    const DURATION_SECS: f32 = 0.80;
    const IMPACT_SECS: f32 = 0.215;
    const CHAIN_CLINKS_SECS: [f32; 3] = [0.038, 0.108, 0.176];
    const GONG_MODES: [(f32, f32, f32); 7] = [
        (146.83, 0.48, 2.8),
        (149.40, 0.34, 3.0),
        (228.00, 0.32, 3.6),
        (356.00, 0.28, 4.4),
        (524.00, 0.22, 5.5),
        (782.00, 0.18, 7.2),
        (1_160.00, 0.14, 9.5),
    ];
    let mut sub_phase = 0.0_f32;
    let mut lp_fast = 0.0_f32;
    let mut lp_slow = 0.0_f32;
    (
        DURATION_SECS,
        Box::new(move |t: f32, n: f32| {
            let whoosh = if t < IMPACT_SECS + 0.03 {
                let frac = (t / (IMPACT_SECS + 0.03)).clamp(0.0, 1.0);
                let arch = (frac * std::f32::consts::PI).sin().max(0.0);
                lp_fast += (n - lp_fast) * (0.08 + 0.20 * arch);
                lp_slow += (n - lp_slow) * 0.022;
                let air = (lp_fast - lp_slow * 0.65) * arch * 1.05;
                let mut chain = 0.0_f32;
                for &cs in &CHAIN_CLINKS_SECS {
                    let cu = t - cs;
                    if !(0.0..=0.045).contains(&cu) {
                        continue;
                    }
                    let c_env = (cu / 0.002).min(1.0) * (-cu * 72.0).exp();
                    chain += ((cu * 1_860.0 * std::f32::consts::TAU).sin() * 0.35
                        + (cu * 3_120.0 * std::f32::consts::TAU).sin() * 0.22)
                        * c_env;
                }
                air + chain
            } else {
                0.0
            };

            let gong = if t >= IMPACT_SECS {
                let u = t - IMPACT_SECS;
                let sub_hz = 36.0 + 54.0 * (-u * 10.5).exp();
                sub_phase = (sub_phase + sub_hz * dt_secs * std::f32::consts::TAU)
                    .rem_euclid(std::f32::consts::TAU);
                let sub = sub_phase.sin() * (-u * 4.8).exp() * 0.72;

                // Characteristic industrial gong splash bloom peaking shortly after strike.
                let bloom = 0.65 + 0.35 * (u / 0.075).min(1.0);
                let attack = (u / 0.003).min(1.0);
                let mut plate = 0.0_f32;
                for &(freq_hz, amp, decay) in &GONG_MODES {
                    plate += (u * freq_hz * std::f32::consts::TAU).sin() * (-u * decay).exp() * amp;
                }
                let strike_burst = if u < 0.025 {
                    n * (1.0 - u / 0.025) * 0.62
                } else {
                    0.0
                };
                (sub + plate * attack * bloom + strike_burst) * 0.88
            } else {
                0.0
            };

            let tail = ((DURATION_SECS - t) / 0.09).clamp(0.0, 1.0);
            ((whoosh + gong) * 0.92).tanh() * tail * 0.92
        }),
    )
}

fn synth_boxing_pow(dt_secs: f32) -> SynthSpec {
    // Spring accordion BOING! launch into classic comic book haymaker POW!
    const DURATION_SECS: f32 = 0.54;
    const POW_START_SECS: f32 = 0.202;
    const POW_STING_HZ: [f32; 4] = [523.25, 659.25, 783.99, 1_046.50];
    let mut spring_phase = 0.0_f32;
    let mut punch_phase = 0.0_f32;
    let mut lp = 0.0_f32;
    (
        DURATION_SECS,
        Box::new(move |t: f32, n: f32| {
            lp += (n - lp) * 0.24;

            let boing = if t < POW_START_SECS + 0.015 {
                let frac = (t / POW_START_SECS).clamp(0.0, 1.0);
                let wobble = 108.0 * (-t * 6.0).exp() * (t * 24.0 * std::f32::consts::TAU).sin();
                let hz = (158.0 + 440.0 * frac + wobble).max(95.0);
                spring_phase = (spring_phase + hz * dt_secs * std::f32::consts::TAU)
                    .rem_euclid(std::f32::consts::TAU);
                let env =
                    (t / 0.008).min(1.0) * ((POW_START_SECS + 0.015 - t) / 0.022).clamp(0.0, 1.0);
                (spring_phase.sin() * 0.62
                    + (spring_phase * 2.0).sin() * 0.34
                    + (spring_phase * 3.0).sin() * 0.16)
                    * env
                    * 0.72
            } else {
                0.0
            };

            let pow = if t >= POW_START_SECS {
                let u = t - POW_START_SECS;
                let punch_hz = 42.0 + 128.0 * (-u * 22.0).exp();
                punch_phase = (punch_phase + punch_hz * dt_secs * std::f32::consts::TAU)
                    .rem_euclid(std::f32::consts::TAU);
                let thump = punch_phase.sin() * (-u * 10.5).exp() * 0.90;
                let slap = if u < 0.032 {
                    (n * 0.85 + lp * 0.45) * (1.0 - u / 0.032).powf(0.8) * 0.88
                } else {
                    0.0
                };
                let sting_env = (u / 0.005).min(1.0) * (-u * 9.2).exp();
                let mut sting = 0.0_f32;
                for &hz in &POW_STING_HZ {
                    sting += (u * hz * std::f32::consts::TAU).sin() * 0.16
                        + (u * hz * 2.0 * std::f32::consts::TAU).sin() * 0.06;
                }
                thump + slap + sting * sting_env
            } else {
                0.0
            };

            let tail = ((DURATION_SECS - t) / 0.05).clamp(0.0, 1.0);
            ((boing + pow) * 0.94).tanh() * tail * 0.90
        }),
    )
}

fn synth_orchestra_harp() -> SynthSpec {
    // Sparkling ascending 9-note symphonic C-major-9th harp & celesta arpeggio.
    const DURATION_SECS: f32 = 0.78;
    const HARP_ARPEGGIO: [(f32, f32, f32, bool); 9] = [
        (0.000, 261.63, 0.32, false),  // C4
        (0.046, 329.63, 0.30, false),  // E4
        (0.092, 392.00, 0.30, false),  // G4
        (0.138, 493.88, 0.28, false),  // B4
        (0.184, 587.33, 0.28, false),  // D5
        (0.230, 659.25, 0.28, false),  // E5
        (0.276, 783.99, 0.28, true),   // G5 + celesta sparkle
        (0.322, 987.77, 0.28, true),   // B5 + celesta sparkle
        (0.368, 1_046.50, 0.34, true), // C6 crowning chord sparkle
    ];
    (
        DURATION_SECS,
        Box::new(move |t: f32, _| {
            let mut sum = 0.0_f32;
            for &(start_secs, freq_hz, amp, has_chime) in &HARP_ARPEGGIO {
                let u = t - start_secs;
                if u < 0.0 {
                    continue;
                }
                let attack = (u / 0.004).min(1.0);
                let fund = (u * freq_hz * std::f32::consts::TAU).sin() * (-u * 4.8).exp() * 0.64;
                let chorus =
                    (u * freq_hz * 1.003 * std::f32::consts::TAU).sin() * (-u * 5.2).exp() * 0.28;
                let h2 =
                    (u * freq_hz * 2.0 * std::f32::consts::TAU).sin() * (-u * 9.5).exp() * 0.26;
                let h3 =
                    (u * freq_hz * 3.0 * std::f32::consts::TAU).sin() * (-u * 15.0).exp() * 0.14;
                let chime = if has_chime {
                    (u * freq_hz * 2.756 * std::f32::consts::TAU).sin() * (-u * 11.5).exp() * 0.16
                } else {
                    0.0
                };
                sum += (fund + chorus + h2 + h3 + chime) * attack * amp;
            }
            let tail = ((DURATION_SECS - t) / 0.11).clamp(0.0, 1.0);
            (sum * 0.95).tanh() * tail * 0.88
        }),
    )
}

fn synth_slingshot_twang(dt_secs: f32) -> SynthSpec {
    // Taut rubber-band pull-back stretch into booming elastic TWANG! launch.
    const DURATION_SECS: f32 = 0.58;
    const RELEASE_SECS: f32 = 0.205;
    let mut stretch_phase = 0.0_f32;
    let mut twang_phase = 0.0_f32;
    let mut lp_fast = 0.0_f32;
    let mut lp_slow = 0.0_f32;
    (
        DURATION_SECS,
        Box::new(move |t: f32, n: f32| {
            let stretch = if t < RELEASE_SECS {
                let frac = (t / RELEASE_SECS).clamp(0.0, 1.0);
                let hz = 138.0 + 210.0 * frac.powf(1.3);
                stretch_phase = (stretch_phase + hz * dt_secs * std::f32::consts::TAU)
                    .rem_euclid(std::f32::consts::TAU);
                let creak = 0.45 + 0.55 * (t * 31.0 * std::f32::consts::TAU).sin().abs();
                let env = (t / 0.018).min(1.0) * (0.55 + 0.45 * frac);
                (stretch_phase.sin() * 0.42
                    + (stretch_phase * 2.0).sin() * 0.28
                    + (stretch_phase * 3.0).sin() * 0.16)
                    * creak
                    * env
                    * 0.58
            } else {
                0.0
            };

            let twang = if t >= RELEASE_SECS {
                let u = t - RELEASE_SECS;
                let base_hz = 96.0 + 148.0 * (1.0 - (-u * 8.2).exp());
                let wobble_hz = 84.0 * (-u * 5.2).exp() * (u * 15.5 * std::f32::consts::TAU).sin();
                let hz = (base_hz + wobble_hz).max(65.0);
                twang_phase = (twang_phase + hz * dt_secs * std::f32::consts::TAU)
                    .rem_euclid(std::f32::consts::TAU);
                let env = (u / 0.004).min(1.0) * (-u * 4.6).exp();
                let cord = twang_phase.sin() * 0.62
                    + (twang_phase * 2.0).sin() * 0.44
                    + (twang_phase * 3.0).sin() * 0.26
                    + (twang_phase * 4.0).sin() * 0.14;
                let snap = if u < 0.022 {
                    n * (1.0 - u / 0.022) * 0.72
                } else {
                    0.0
                };
                lp_fast += (n - lp_fast) * 0.22;
                lp_slow += (n - lp_slow) * 0.04;
                let launch_air = (lp_fast - lp_slow * 0.65) * (-u * 10.5).exp() * 0.60;
                cord * env * 0.84 + snap + launch_air
            } else {
                0.0
            };

            let tail = ((DURATION_SECS - t) / 0.055).clamp(0.0, 1.0);
            ((stretch + twang) * 0.94).tanh() * tail * 0.90
        }),
    )
}

fn synth_snowglobe_chime() -> SynthSpec {
    // Magical crystalline glass-bell shimmer + swirling winter blizzard gust.
    const DURATION_SECS: f32 = 0.76;
    const GLASS_CHIMES: [(f32, f32, f32); 8] = [
        (0.028, 1_318.51, 0.30), // E6
        (0.092, 987.77, 0.28),   // B5
        (0.156, 1_661.22, 0.30), // G#6
        (0.222, 1_479.98, 0.28), // F#6
        (0.288, 1_975.53, 0.30), // B6
        (0.354, 2_637.02, 0.28), // E7
        (0.422, 2_489.02, 0.26), // D#7
        (0.492, 3_951.07, 0.24), // B7 crowning frost sparkle
    ];
    let mut lp_fast = 0.0_f32;
    let mut lp_slow = 0.0_f32;
    (
        DURATION_SECS,
        Box::new(move |t: f32, n: f32| {
            let u = (t / DURATION_SECS).clamp(0.0, 1.0);
            let gust_arch = (u * std::f32::consts::PI).sin().max(0.0).powf(0.9);
            let swirl = 0.65 + 0.35 * (t * 3.6 * std::f32::consts::TAU).sin();
            lp_fast += (n - lp_fast) * (0.12 + 0.24 * gust_arch);
            lp_slow += (n - lp_slow) * 0.025;
            let wind = (lp_fast - lp_slow * 0.65) * gust_arch * swirl * 0.72;
            let frost_sparkle = (n - lp_fast) * gust_arch * 0.14;

            let mut chimes = 0.0_f32;
            for &(start_secs, freq_hz, amp) in &GLASS_CHIMES {
                let cu = t - start_secs;
                if cu < 0.0 {
                    continue;
                }
                let env = (cu / 0.003).min(1.0) * (-cu * 7.8).exp();
                let bell = (cu * freq_hz * std::f32::consts::TAU).sin() * 0.62
                    + (cu * freq_hz * 1.0035 * std::f32::consts::TAU).sin() * 0.36
                    + (cu * (freq_hz * 2.756).min(9_500.0) * std::f32::consts::TAU).sin()
                        * 0.16
                        * (-cu * 15.0).exp();
                chimes += bell * env * amp;
            }

            let tail = ((DURATION_SECS - t) / 0.095).clamp(0.0, 1.0);
            ((chimes + wind + frost_sparkle) * 0.94).tanh() * tail * 0.88
        }),
    )
}

fn synth_elevator_ding() -> SynthSpec {
    // Warm two-tone brass elevator bell chime (E5 -> C5 with soft harmonic overtones).
    const DURATION_SECS: f32 = 0.72;
    const TONES: [(f32, f32, f32); 2] = [
        (0.000, 659.25, 0.52), // E5
        (0.165, 523.25, 0.56), // C5
    ];
    (
        DURATION_SECS,
        Box::new(move |t: f32, _| {
            let mut sum = 0.0_f32;
            for &(start_secs, freq_hz, amp) in &TONES {
                let u = t - start_secs;
                if u < 0.0 {
                    continue;
                }
                let attack = (u / 0.005).min(1.0);
                let fund = (u * freq_hz * std::f32::consts::TAU).sin() * (-u * 5.2).exp() * 0.70;
                let warmth =
                    (u * freq_hz * 1.002 * std::f32::consts::TAU).sin() * (-u * 5.8).exp() * 0.25;
                let bell =
                    (u * freq_hz * 2.0 * std::f32::consts::TAU).sin() * (-u * 9.5).exp() * 0.28
                        + (u * freq_hz * 2.756 * std::f32::consts::TAU).sin()
                            * (-u * 14.0).exp()
                            * 0.16;
                sum += (fund + warmth + bell) * attack * amp;
            }
            let tail = ((DURATION_SECS - t) / 0.09).clamp(0.0, 1.0);
            (sum * 0.90).tanh() * tail * 0.85
        }),
    )
}

fn synth_elevator_door(dt_secs: f32) -> SynthSpec {
    // Soft pneumatic air slide paired with a muted linear rail glide.
    const DURATION_SECS: f32 = 0.56;
    let mut lp_fast = 0.0_f32;
    let mut lp_slow = 0.0_f32;
    let mut rail_phase = 0.0_f32;
    (
        DURATION_SECS,
        Box::new(move |t: f32, n: f32| {
            let u = (t / DURATION_SECS).clamp(0.0, 1.0);
            let env = (u / 0.12).min(1.0) * ((DURATION_SECS - t) / 0.14).clamp(0.0, 1.0);
            lp_fast += (n - lp_fast) * (0.16 + 0.08 * (1.0 - u));
            lp_slow += (n - lp_slow) * 0.035;
            let hiss = (lp_fast - lp_slow * 0.72) * 0.95;

            let motor_hz = 112.0 + 38.0 * (u * std::f32::consts::PI).sin();
            rail_phase = (rail_phase + motor_hz * dt_secs * std::f32::consts::TAU)
                .rem_euclid(std::f32::consts::TAU);
            let glide = (rail_phase.sin() * 0.30 + (rail_phase * 2.0).sin() * 0.12) * 0.65;
            let latch = if u > 0.84 {
                let lu = (u - 0.84) * DURATION_SECS;
                (lu * 185.0 * std::f32::consts::TAU).sin() * (-lu * 38.0).exp() * 0.38
            } else {
                0.0
            };
            ((hiss + glide + latch) * env * 0.95).tanh() * 0.78
        }),
    )
}

fn synth_elevator_button(dt_secs: f32) -> SynthSpec {
    // Crisp tactile push-button snap plus tiny warm feedback pip.
    const DURATION_SECS: f32 = 0.12;
    let mut pip_phase = 0.0_f32;
    (
        DURATION_SECS,
        Box::new(move |t: f32, n: f32| {
            let click = if t < 0.022 {
                let env = (t / 0.0015).min(1.0) * (-t * 165.0).exp();
                let body = (t * 1_480.0 * std::f32::consts::TAU).sin() * 0.55
                    + (t * 2_920.0 * std::f32::consts::TAU).sin() * 0.25
                    + n * 0.38;
                body * env * 0.82
            } else {
                0.0
            };
            let pip = if t >= 0.014 {
                let u = t - 0.014;
                let freq_hz = 980.0 + 180.0 * (u / 0.106).min(1.0);
                pip_phase = (pip_phase + freq_hz * dt_secs * std::f32::consts::TAU)
                    .rem_euclid(std::f32::consts::TAU);
                let env = (u / 0.004).min(1.0) * (-u * 32.0).exp();
                pip_phase.sin() * env * 0.42
            } else {
                0.0
            };
            let tail = ((DURATION_SECS - t) / 0.02).clamp(0.0, 1.0);
            ((click + pip) * 0.95).tanh() * tail * 0.84
        }),
    )
}

/// Canonical Godot audio bus name for gameplay SFX and dedicated story/chime voices.
pub const SFX_BUS_NAME: &str = "SFX";

const SFX_VOICE_COUNT: usize = 8;
const STORY_VOICE_COUNT: usize = 3;
const DEFAULT_SFX_VOLUME_DB: f32 = -5.0;

/// Returns `Some(preferred)` when `AudioServer` exposes that bus, falling back to `Some("Master")`,
/// or `None` when `AudioServer` exposes zero buses (e.g., dummy headless mode with no layout).
pub(crate) fn resolve_audio_bus(preferred: &'static str) -> Option<&'static str> {
    let server = AudioServer::singleton();
    if server.get_bus_count() <= 0 {
        return None;
    }
    if server.get_bus_index(preferred) >= 0 {
        return Some(preferred);
    }
    if server.get_bus_index("Master") >= 0 {
        return Some("Master");
    }
    None
}

pub(crate) fn pcm_to_wav(pcm: &[i16]) -> Gd<AudioStreamWav> {
    let mut bytes = Vec::with_capacity(pcm.len() * 2);
    for s in pcm {
        bytes.extend_from_slice(&s.to_le_bytes());
    }
    let mut wav = AudioStreamWav::new_gd();
    wav.set_format(WavFormat::FORMAT_16_BITS);
    wav.set_mix_rate(SAMPLE_RATE as i32);
    wav.set_stereo(false);
    wav.set_data(&PackedByteArray::from(bytes.as_slice()));
    wav
}

fn spawn_pooled_player(
    parent: &mut Gd<Node>,
    name: &str,
    bus_name: Option<&'static str>,
) -> Gd<AudioStreamPlayer> {
    let mut p = AudioStreamPlayer::new_alloc();
    p.set_name(name);
    p.set_volume_db(DEFAULT_SFX_VOLUME_DB);
    if let Some(bus) = bus_name {
        p.set_bus(bus);
    }
    parent.add_child(&p);
    p
}

fn teardown_players(players: &mut Vec<Gd<AudioStreamPlayer>>) {
    for mut p in players.drain(..) {
        if p.is_instance_valid() {
            p.stop();
            if let Some(mut parent) = p.get_parent() {
                parent.remove_child(&p);
            }
            p.queue_free();
        }
    }
}

const SFX_BURST_COOLDOWN_SECS: f64 = 0.038;
const AUDIO_MIN_VOLUME_DB: f32 = -80.0;
const AUDIO_MAX_VOLUME_DB: f32 = 6.0;
const AUDIO_FALLBACK_VOLUME_DB: f32 = -6.0;

/// Minimum retrigger interval in seconds for high-frequency burst impact/vocal SFX.
/// UI clicks, chimes, and one-shot fanfares return `0.0` so intentional cues never drop.
pub const fn sfx_retrigger_cooldown_secs(kind: SfxKind) -> f64 {
    match kind {
        SfxKind::WoodCrash
        | SfxKind::NpcYelp
        | SfxKind::ChickenCluck
        | SfxKind::Splash
        | SfxKind::BoingSpring
        | SfxKind::PaintballSplat
        | SfxKind::BubblePop
        | SfxKind::MimeGlassBonk
        | SfxKind::BrickYowch
        | SfxKind::DominoClack
        | SfxKind::PinballDing
        | SfxKind::SlipWhistle
        | SfxKind::TimeStopTick => SFX_BURST_COOLDOWN_SECS,
        _ => 0.0,
    }
}

/// Sanitizes pitch jitter and gain into finite, safe Godot `AudioStreamPlayer` bounds.
pub fn sanitize_audio_params(pitch_jitter: f32, volume_db: f32) -> (f32, f32) {
    let pitch_scale = if pitch_jitter.is_finite() {
        (1.0 + pitch_jitter).clamp(0.5, 2.0)
    } else {
        1.0
    };
    let safe_db = if volume_db.is_finite() {
        volume_db.clamp(AUDIO_MIN_VOLUME_DB, AUDIO_MAX_VOLUME_DB)
    } else {
        AUDIO_FALLBACK_VOLUME_DB
    };
    (pitch_scale, safe_db)
}

/// Picks an idle voice first (scanning round-robin from `cursor`), falling back to stealing the
/// oldest active voice (smallest `play_seq`) so newly triggered cues are never clobbered.
pub fn pick_voice_slot(is_playing: &[bool], play_seq: &[u64], cursor: usize) -> Option<usize> {
    let len = is_playing.len();
    if len == 0 || play_seq.len() != len {
        return None;
    }
    let start = cursor % len;
    for offset in 0..len {
        let idx = (start + offset) % len;
        if !is_playing[idx] {
            return Some(idx);
        }
    }
    let mut oldest_idx = start;
    let mut oldest_seq = play_seq[start];
    for offset in 1..len {
        let idx = (start + offset) % len;
        if play_seq[idx] < oldest_seq {
            oldest_seq = play_seq[idx];
            oldest_idx = idx;
        }
    }
    Some(oldest_idx)
}

pub struct AudioBank {
    streams: [Gd<AudioStreamWav>; SfxKind::COUNT],
    players: Vec<Gd<AudioStreamPlayer>>,
    play_seq: Vec<u64>,
    cursor: usize,
    story_players: Vec<Gd<AudioStreamPlayer>>,
    story_play_seq: Vec<u64>,
    story_cursor: usize,
    seq_counter: u64,
    start_instant: std::time::Instant,
    last_play_secs: [f64; SfxKind::COUNT],
}

impl AudioBank {
    pub fn new(parent: &mut Gd<Node>) -> Self {
        let streams = std::array::from_fn(|idx| pcm_to_wav(&synthesize_pcm(SfxKind::ALL[idx])));
        let bus_name = resolve_audio_bus(SFX_BUS_NAME);

        let mut players = Vec::with_capacity(SFX_VOICE_COUNT);
        for i in 0..SFX_VOICE_COUNT {
            players.push(spawn_pooled_player(
                parent,
                &format!("SfxPlayer{i}"),
                bus_name,
            ));
        }

        let mut story_players = Vec::with_capacity(STORY_VOICE_COUNT);
        for i in 0..STORY_VOICE_COUNT {
            story_players.push(spawn_pooled_player(
                parent,
                &format!("StoryVoice{i}"),
                bus_name,
            ));
        }

        Self {
            streams,
            players,
            play_seq: vec![0; SFX_VOICE_COUNT],
            cursor: 0,
            story_players,
            story_play_seq: vec![0; STORY_VOICE_COUNT],
            story_cursor: 0,
            seq_counter: 0,
            start_instant: std::time::Instant::now(),
            last_play_secs: [-10.0; SfxKind::COUNT],
        }
    }

    pub fn play(&mut self, kind: SfxKind, pitch_jitter: f32, volume_db: f32) {
        if self.players.is_empty() {
            return;
        }
        let now_secs = self.start_instant.elapsed().as_secs_f64();
        let cooldown = sfx_retrigger_cooldown_secs(kind);
        let kind_idx = kind as usize;
        if cooldown > 0.0 && now_secs - self.last_play_secs[kind_idx] < cooldown {
            return;
        }
        let mut playing = [false; SFX_VOICE_COUNT];
        let count = self.players.len().min(SFX_VOICE_COUNT);
        for (i, p) in self.players.iter().take(count).enumerate() {
            playing[i] = p.is_instance_valid() && p.is_playing();
        }
        let Some(slot) = pick_voice_slot(&playing[..count], &self.play_seq[..count], self.cursor)
        else {
            return;
        };
        self.cursor = (slot + 1) % count;
        let player = &mut self.players[slot];
        if !player.is_instance_valid() {
            return;
        }
        self.seq_counter = self.seq_counter.wrapping_add(1);
        self.play_seq[slot] = self.seq_counter;
        self.last_play_secs[kind_idx] = now_secs;

        let (pitch_scale, safe_db) = sanitize_audio_params(pitch_jitter, volume_db);
        player.set_stream(&self.streams[kind_idx]);
        player.set_pitch_scale(pitch_scale);
        player.set_volume_db(safe_db);
        player.play();
    }

    /// Plays a story or PA sting on dedicated `StoryVoice0..2` channels so gameplay SFX are never starved.
    pub fn play_story_chime(&mut self, kind: SfxKind, pitch_jitter: f32, volume_db: f32) {
        if self.story_players.is_empty() {
            return;
        }
        let mut playing = [false; STORY_VOICE_COUNT];
        let count = self.story_players.len().min(STORY_VOICE_COUNT);
        for (i, p) in self.story_players.iter().take(count).enumerate() {
            playing[i] = p.is_instance_valid() && p.is_playing();
        }
        let Some(slot) = pick_voice_slot(
            &playing[..count],
            &self.story_play_seq[..count],
            self.story_cursor,
        ) else {
            return;
        };
        self.story_cursor = (slot + 1) % count;
        let player = &mut self.story_players[slot];
        if !player.is_instance_valid() {
            return;
        }
        self.seq_counter = self.seq_counter.wrapping_add(1);
        self.story_play_seq[slot] = self.seq_counter;

        let (pitch_scale, safe_db) = sanitize_audio_params(pitch_jitter, volume_db);
        player.set_stream(&self.streams[kind as usize]);
        player.set_pitch_scale(pitch_scale);
        player.set_volume_db(safe_db);
        player.play();
    }

    /// Stops, detaches, and queues deletion of all gameplay SFX and story voice players (`0` orphans).
    pub fn shutdown(&mut self) {
        teardown_players(&mut self.players);
        teardown_players(&mut self.story_players);
        self.play_seq.clear();
        self.story_play_seq.clear();
        self.cursor = 0;
        self.story_cursor = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voice_allocator_prefers_idle_voices_and_steals_oldest_when_full() {
        // Busy slot 0, idle slot 1 -> skips busy slot 0 even when cursor == 0.
        let playing = [true, false, true, false];
        let seq = [10, 5, 20, 1];
        assert_eq!(pick_voice_slot(&playing, &seq, 0), Some(1));
        assert_eq!(pick_voice_slot(&playing, &seq, 2), Some(3));

        // All voices busy -> steals lowest play_seq (slot 3 with seq 4), not cursor 0.
        let all_busy = [true, true, true, true];
        let seq_full = [15, 22, 9, 4];
        assert_eq!(pick_voice_slot(&all_busy, &seq_full, 0), Some(3));
        assert_eq!(pick_voice_slot(&[], &[], 0), None);
    }

    #[test]
    fn sanitize_audio_params_clamps_non_finite_and_extreme_values() {
        assert_eq!(sanitize_audio_params(f32::NAN, f32::INFINITY), (1.0, AUDIO_FALLBACK_VOLUME_DB));
        assert_eq!(sanitize_audio_params(5.0, 24.0), (2.0, AUDIO_MAX_VOLUME_DB));
        assert_eq!(sanitize_audio_params(-5.0, -140.0), (0.5, AUDIO_MIN_VOLUME_DB));
        assert!(sfx_retrigger_cooldown_secs(SfxKind::WoodCrash) > 0.0);
        assert_eq!(sfx_retrigger_cooldown_secs(SfxKind::ElevatorButton), 0.0);
    }

    #[test]
    fn all_sfx_synthesize_non_silent_pcm() {
        assert_eq!(SfxKind::ALL.len(), SfxKind::COUNT);
        for (idx, &kind) in SfxKind::ALL.iter().enumerate() {
            assert_eq!(kind as usize, idx, "SfxKind::ALL out of order at {idx}");
            let pcm = synthesize_pcm(kind);
            assert!(pcm.len() > 2000, "SFX {kind:?} too short: {}", pcm.len());
            let max_abs = pcm.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
            assert!(max_abs > 1000, "SFX {kind:?} nearly silent: {max_abs}");
        }
    }

    #[test]
    fn wearable_ability_sfx_are_distinct_and_non_empty() {
        let wearable_kinds = [
            SfxKind::LaserZap,
            SfxKind::MagicChime,
            SfxKind::WindWhoosh,
            SfxKind::TubaHonk,
            SfxKind::BoingSpring,
            SfxKind::MagnetHum,
            SfxKind::PlungerPop,
            SfxKind::TimeSlowDown,
            SfxKind::TimeStopTick,
            SfxKind::TimeResumeBoom,
            SfxKind::SplatienSplat,
            SfxKind::SplatienPop,
            SfxKind::FireworkWhistle,
            SfxKind::DiscoGroove,
            SfxKind::SlipWhistle,
            SfxKind::BowlingStrike,
            SfxKind::ShrinkZap,
            SfxKind::KaijuRoar,
            SfxKind::MimeGlassBonk,
            SfxKind::PsiHum,
            SfxKind::CryoFreeze,
            SfxKind::BubblePop,
            SfxKind::WhoopeeFart,
            SfxKind::VendingCrash,
            SfxKind::ClownHonk,
            SfxKind::BrickYowch,
            SfxKind::PortalWhoosh,
            SfxKind::ThunderRecall,
            SfxKind::ScannerBeep,
        ];
        let samples: Vec<Vec<i16>> = wearable_kinds.iter().map(|&k| synthesize_pcm(k)).collect();
        for (i, pcm) in samples.iter().enumerate() {
            assert!(
                pcm.len() >= 6000,
                "Wearable SFX {:?} shorter than expected: {}",
                wearable_kinds[i],
                pcm.len()
            );
            for j in (i + 1)..samples.len() {
                assert_ne!(
                    pcm, &samples[j],
                    "Wearable SFX {:?} and {:?} synthesized identical PCM",
                    wearable_kinds[i], wearable_kinds[j]
                );
            }
        }
    }

    #[test]
    fn secret_discovery_and_relic_pickup_sfx_are_distinct_and_rich() {
        let secret = synthesize_pcm(SfxKind::SecretDiscovery);
        let relic = synthesize_pcm(SfxKind::RelicPickup);
        let landmark = synthesize_pcm(SfxKind::LandmarkFanfare);
        let activity = synthesize_pcm(SfxKind::ActivityChime);

        assert!(
            secret.len() >= (SAMPLE_RATE as usize),
            "SecretDiscovery too short"
        );
        assert!(
            relic.len() >= (SAMPLE_RATE as usize * 4) / 5,
            "RelicPickup too short"
        );
        assert_ne!(secret, relic);
        assert_ne!(secret, landmark);
        assert_ne!(relic, activity);
    }

    #[test]
    fn water_sfx_synthesize_distinct_non_silent_pcm() {
        let water_kinds = [
            SfxKind::WaterDive,
            SfxKind::WaterBreach,
            SfxKind::WaterBubble,
            SfxKind::SwimStroke,
        ];
        let samples: Vec<Vec<i16>> = water_kinds.iter().map(|&k| synthesize_pcm(k)).collect();
        for (i, pcm) in samples.iter().enumerate() {
            assert!(
                pcm.len() >= 5000,
                "Water SFX {:?} too short: {}",
                water_kinds[i],
                pcm.len()
            );
            let max_abs = pcm.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
            assert!(
                max_abs > 1500,
                "Water SFX {:?} nearly silent: {max_abs}",
                water_kinds[i]
            );
            for j in (i + 1)..samples.len() {
                assert_ne!(
                    pcm, &samples[j],
                    "Water SFX {:?} and {:?} synthesized identical PCM",
                    water_kinds[i], water_kinds[j]
                );
            }
        }
    }

    #[test]
    fn pack3_wearable_sfx_synthesize_distinct_non_silent_pcm() {
        let pack3_kinds = [
            SfxKind::ElectricZap,
            SfxKind::ChickenStampede,
            SfxKind::PinataBurst,
            SfxKind::TrainWhistle,
            SfxKind::BeeBuzz,
            SfxKind::UfoBeam,
            SfxKind::PieSplat,
            SfxKind::RubberSquawk,
            SfxKind::AirhornCheer,
            SfxKind::TongClack,
            SfxKind::KaraokeSinging,
            SfxKind::ReceiptWhip,
            SfxKind::BalloonSqueak,
            SfxKind::BubbleWrapPop,
        ];
        assert_eq!(pack3_kinds.len(), 14);
        let samples: Vec<Vec<i16>> = pack3_kinds.iter().map(|&k| synthesize_pcm(k)).collect();
        for (i, pcm) in samples.iter().enumerate() {
            assert!(
                pcm.len() >= 6_000,
                "Pack 3 SFX {:?} shorter than expected: {}",
                pack3_kinds[i],
                pcm.len()
            );
            let max_abs = pcm.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
            assert!(
                max_abs > 2_000,
                "Pack 3 SFX {:?} too quiet: {max_abs}",
                pack3_kinds[i]
            );
            for j in (i + 1)..samples.len() {
                assert_ne!(
                    pcm, &samples[j],
                    "Pack 3 SFX {:?} and {:?} synthesized identical PCM",
                    pack3_kinds[i], pack3_kinds[j]
                );
            }
        }
        // Verify distinctness against thematically adjacent existing variants.
        assert_ne!(
            synthesize_pcm(SfxKind::ElectricZap),
            synthesize_pcm(SfxKind::LaserZap)
        );
        assert_ne!(
            synthesize_pcm(SfxKind::ChickenStampede),
            synthesize_pcm(SfxKind::ChickenCluck)
        );
        assert_ne!(
            synthesize_pcm(SfxKind::TrainWhistle),
            synthesize_pcm(SfxKind::TrainHorn)
        );
        assert_ne!(
            synthesize_pcm(SfxKind::PieSplat),
            synthesize_pcm(SfxKind::SplatienSplat)
        );
        assert_ne!(
            synthesize_pcm(SfxKind::BubbleWrapPop),
            synthesize_pcm(SfxKind::BubblePop)
        );
    }

    fn synthesize_raw_f32(kind: SfxKind) -> Vec<f32> {
        let sr = SAMPLE_RATE as f32;
        let dt = sr.recip();
        let mut seed: u32 = PRNG_SEED_BASE ^ (kind as u32).wrapping_mul(PRNG_KIND_MIX);
        let mut next_noise = || -> f32 {
            seed = seed.wrapping_mul(PRNG_LCG_MUL).wrapping_add(PRNG_LCG_INC);
            ((seed >> 16) as f32 / 32_768.0) - 1.0
        };
        let (duration, mut f) = build_synth(kind, dt);
        let total = (duration * sr) as usize;
        let mut samples = Vec::with_capacity(total);
        for i in 0..total {
            let t = i as f32 / sr;
            samples.push(f(t, next_noise()));
        }
        samples
    }

    #[test]
    fn pack4_wearable_sfx_are_finite_audible_clamped_and_distinct() {
        let pack4_kinds = [
            SfxKind::PinballDing,
            SfxKind::DominoClack,
            SfxKind::CuckooChime,
            SfxKind::MoleDig,
            SfxKind::OrbitalIon,
            SfxKind::HeliRotor,
            SfxKind::VolcanoMortar,
            SfxKind::AuctionGavel,
            SfxKind::TorpedoSonar,
            SfxKind::ArcWelder,
            SfxKind::AnvilClang,
            SfxKind::ConveyorHum,
            SfxKind::ToasterDing,
            SfxKind::ZiplineZip,
            SfxKind::PaintballSplat,
            SfxKind::HotPotatoTick,
            SfxKind::CoasterLoop,
            SfxKind::FishingReel,
            SfxKind::WreckingGong,
            SfxKind::BoxingPow,
            SfxKind::OrchestraHarp,
            SfxKind::SlingshotTwang,
            SfxKind::SnowglobeChime,
        ];
        assert_eq!(pack4_kinds.len(), 23);
        assert_eq!(SfxKind::COUNT, 89);

        let max_clamped_pcm = (PCM_CLAMP_LIMIT * i16::MAX as f32) as u16;
        let mut pack4_pcms: Vec<Vec<i16>> = Vec::with_capacity(pack4_kinds.len());

        for (offset, &kind) in pack4_kinds.iter().enumerate() {
            assert_eq!(
                kind as usize,
                63 + offset,
                "Pack 4 discriminant mismatch for {kind:?}"
            );

            let raw = synthesize_raw_f32(kind);
            assert!(
                raw.len() >= 8_000,
                "Pack 4 SFX {kind:?} too short: {} samples",
                raw.len()
            );
            assert!(
                raw.iter().all(|s| s.is_finite()),
                "Pack 4 SFX {kind:?} produced non-finite float samples"
            );

            let pcm = synthesize_pcm(kind);
            assert_eq!(pcm.len(), raw.len());
            assert_eq!(
                pcm,
                synthesize_pcm(kind),
                "Pack 4 SFX {kind:?} synthesis is non-deterministic"
            );

            let max_abs = pcm.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
            assert!(
                max_abs > 4_000,
                "Pack 4 SFX {kind:?} peak too quiet: {max_abs}"
            );
            assert!(
                max_abs <= max_clamped_pcm,
                "Pack 4 SFX {kind:?} exceeded clamp limit: {max_abs} > {max_clamped_pcm}"
            );

            let mean_sq = pcm
                .iter()
                .map(|&s| {
                    let v = s as f64 / i16::MAX as f64;
                    v * v
                })
                .sum::<f64>()
                / pcm.len() as f64;
            let rms = mean_sq.sqrt();
            assert!(rms > 0.03, "Pack 4 SFX {kind:?} RMS too quiet: {rms:.4}");

            let last_abs = pcm.last().copied().unwrap_or(0).unsigned_abs();
            assert!(
                last_abs < 1_000,
                "Pack 4 SFX {kind:?} did not fade cleanly at tail: {last_abs}"
            );

            pack4_pcms.push(pcm);
        }

        // Every Pack 4 SFX must be pairwise distinct from every other Pack 4 SFX.
        for i in 0..pack4_pcms.len() {
            for j in (i + 1)..pack4_pcms.len() {
                assert_ne!(
                    pack4_pcms[i], pack4_pcms[j],
                    "Pack 4 SFX {:?} and {:?} synthesized identical PCM",
                    pack4_kinds[i], pack4_kinds[j]
                );
            }
        }

        // Verify distinctness against thematically adjacent pre-Pack-4 variants.
        let adjacent_pairs = [
            (SfxKind::PinballDing, SfxKind::RelicPickup),
            (SfxKind::DominoClack, SfxKind::BowlingStrike),
            (SfxKind::CuckooChime, SfxKind::BoingSpring),
            (SfxKind::MoleDig, SfxKind::WoodCrash),
            (SfxKind::OrbitalIon, SfxKind::ThunderRecall),
            (SfxKind::HeliRotor, SfxKind::WindWhoosh),
            (SfxKind::VolcanoMortar, SfxKind::CannonBoom),
            (SfxKind::AuctionGavel, SfxKind::TongClack),
            (SfxKind::TorpedoSonar, SfxKind::WaterDive),
            (SfxKind::ArcWelder, SfxKind::ElectricZap),
            (SfxKind::AnvilClang, SfxKind::LadleClang),
            (SfxKind::ConveyorHum, SfxKind::MagnetHum),
            (SfxKind::ToasterDing, SfxKind::ActivityChime),
            (SfxKind::ZiplineZip, SfxKind::ReceiptWhip),
            (SfxKind::PaintballSplat, SfxKind::PieSplat),
            (SfxKind::HotPotatoTick, SfxKind::ScannerBeep),
            (SfxKind::CoasterLoop, SfxKind::TrainWhistle),
            (SfxKind::FishingReel, SfxKind::PlungerPop),
            (SfxKind::WreckingGong, SfxKind::VendingCrash),
            (SfxKind::BoxingPow, SfxKind::BoingSpring),
            (SfxKind::OrchestraHarp, SfxKind::SecretDiscovery),
            (SfxKind::SlingshotTwang, SfxKind::BoingSpring),
            (SfxKind::SnowglobeChime, SfxKind::CryoFreeze),
        ];
        for (pack4, existing) in adjacent_pairs {
            assert_ne!(
                synthesize_pcm(pack4),
                synthesize_pcm(existing),
                "Pack 4 SFX {pack4:?} matched existing {existing:?}"
            );
        }
    }

    #[test]
    fn elevator_sfx_are_finite_audible_and_distinct() {
        let kinds = [
            SfxKind::ElevatorDing,
            SfxKind::ElevatorDoor,
            SfxKind::ElevatorButton,
        ];
        let pcms: Vec<Vec<i16>> = kinds
            .iter()
            .map(|&kind| {
                let raw = synthesize_raw_f32(kind);
                assert!(
                    raw.iter().all(|s| s.is_finite()),
                    "Elevator SFX {kind:?} produced non-finite float samples"
                );
                let pcm = synthesize_pcm(kind);
                assert!(pcm.len() > 2_000, "Elevator SFX {kind:?} too short");
                let max_abs = pcm.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
                assert!(max_abs > 3_000, "Elevator SFX {kind:?} too quiet: {max_abs}");
                let last_abs = pcm.last().copied().unwrap_or(0).unsigned_abs();
                assert!(
                    last_abs < 1_000,
                    "Elevator SFX {kind:?} did not fade cleanly at tail: {last_abs}"
                );
                pcm
            })
            .collect();
        for i in 0..pcms.len() {
            for j in (i + 1)..pcms.len() {
                assert_ne!(
                    pcms[i], pcms[j],
                    "Elevator SFX {:?} and {:?} matched",
                    kinds[i], kinds[j]
                );
            }
        }
        assert_ne!(
            synthesize_pcm(SfxKind::ElevatorDing),
            synthesize_pcm(SfxKind::ToasterDing)
        );
    }
}
