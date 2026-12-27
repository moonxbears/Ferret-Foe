//! Pure-Rust UDP multiplayer networking core for Frizzy Foe.
//!
//! All wire encoding (`protocol`), join-code math (`join_code`), and UDP session/relay/
//! interpolation logic (`session`) are Godot-free and unit-tested directly under `cargo test`.
//! Only [`prefs::MultiplayerPrefs`] touches Godot's `user://` filesystem via atomic writes.
//!
//! # Units & Invariants
//! - Distances/positions in metres (`_M`), velocities in metres/second (`_MPS`).
//! - Angles in radians (`_RAD`), time/timers in seconds (`_SECS`) or milliseconds (`_MS`).
//! - Rates in hertz (`_HZ`).
//! - Zero panics across malformed UDP packets or OS socket errors; all failures return `Result`.

pub mod join_code;
pub mod prefs;
pub mod protocol;
pub mod session;

pub use join_code::{
    decode_join_code, detect_local_lan_ipv4, directed_subnet_broadcast, encode_join_code,
    parse_join_target, sanitize_player_name, sanitize_short_tag, sanitize_short_text,
};
pub use prefs::MultiplayerPrefs;
pub use protocol::PROTOCOL_VERSION;
pub use session::MultiplayerSession;

/// Canonical game version sourced directly from `rust/Cargo.toml`.
pub const GAME_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Human-readable OS platform tag for the compiled binary.
pub const LOCAL_PLATFORM_TAG: &str = if cfg!(target_os = "linux") {
    "Linux"
} else if cfg!(target_os = "windows") {
    "Windows"
} else if cfg!(target_os = "macos") {
    "macOS"
} else if cfg!(target_os = "android") {
    "Android"
} else if cfg!(target_os = "ios") {
    "iOS"
} else {
    "Unknown"
};

const FNV_OFFSET: u32 = 0x811C_9DC5;
const FNV_PRIME: u32 = 0x0100_0193;

#[inline]
const fn fnv_mix_byte(mut hash: u32, byte: u8) -> u32 {
    hash ^= byte as u32;
    hash = hash.wrapping_mul(FNV_PRIME);
    hash
}

#[inline]
const fn fnv_mix_u32(mut hash: u32, val: u32) -> u32 {
    let bytes = val.to_le_bytes();
    hash = fnv_mix_byte(hash, bytes[0]);
    hash = fnv_mix_byte(hash, bytes[1]);
    hash = fnv_mix_byte(hash, bytes[2]);
    fnv_mix_byte(hash, bytes[3])
}

#[inline]
const fn fnv_mix_str(mut hash: u32, text: &str) -> u32 {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        hash = fnv_mix_byte(hash, bytes[i]);
        i += 1;
    }
    fnv_mix_byte(hash, 0xFF)
}

/// Deterministically hashes canonical content catalog sizes with FNV-1a (32-bit).
pub const fn compute_content_compat_hash(
    gear_count: usize,
    landmark_count: usize,
    prop_kind_count: usize,
) -> u32 {
    let mut hash = FNV_OFFSET;
    hash = fnv_mix_u32(hash, gear_count as u32);
    hash = fnv_mix_u32(hash, landmark_count as u32);
    fnv_mix_u32(hash, prop_kind_count as u32)
}

/// Deterministically hashes full canonical gear, landmark, and prop catalogs with FNV-1a (32-bit)
/// so reordering, renaming, or swapping entries without changing lengths still rejects mismatches.
pub const fn compute_full_content_compat_hash(
    gear_catalog: &[crate::player::gear::catalog::GearSpec],
    landmarks: &[crate::world::landmarks::LandmarkSpec],
    prop_kinds: &[crate::world::builders::PropKind],
) -> u32 {
    let mut hash = compute_content_compat_hash(
        gear_catalog.len(),
        landmarks.len(),
        prop_kinds.len(),
    );
    let mut i = 0;
    while i < gear_catalog.len() {
        let spec = &gear_catalog[i];
        hash = fnv_mix_u32(hash, spec.kind as u32);
        hash = fnv_mix_u32(hash, spec.slot as u32);
        hash = fnv_mix_str(hash, spec.name);
        i += 1;
    }
    let mut j = 0;
    while j < landmarks.len() {
        let lm = &landmarks[j];
        hash = fnv_mix_u32(hash, lm.id as u32);
        hash = fnv_mix_u32(hash, lm.district as u32);
        hash = fnv_mix_str(hash, lm.name);
        hash = fnv_mix_str(hash, lm.short_name);
        j += 1;
    }
    let mut k = 0;
    while k < prop_kinds.len() {
        hash = fnv_mix_u32(hash, prop_kinds[k] as u32);
        k += 1;
    }
    hash
}

/// Compile-time content compatibility hash derived from canonical wearable, landmark,
/// and destructible prop catalogs (counts + IDs/slots/names/order) so mismatched builds
/// cannot silently desync.
pub const CONTENT_COMPAT_HASH: u32 = compute_full_content_compat_hash(
    &crate::player::gear::GEAR_CATALOG,
    &crate::world::landmarks::LANDMARKS,
    &crate::physics::props::ALL_PROP_KINDS,
);

/// Returns the canonical content compatibility hash for the running build.
#[inline]
pub const fn content_compat_hash() -> u32 {
    CONTENT_COMPAT_HASH
}

/// Default UDP port for host game traffic.
pub const DEFAULT_MP_PORT: u16 = 7777;
/// Default UDP port for LAN lobby discovery beacons.
pub const LAN_DISCOVERY_PORT: u16 = 7778;
/// Maximum total players supported in a single session (host + remotes).
pub const MAX_PLAYERS: usize = 8;
/// Maximum simultaneous remote peers connected to a host.
pub const MAX_REMOTE_PLAYERS: usize = 7;
/// Reserved stable player identifier assigned to the session host.
pub const HOST_PLAYER_ID: PlayerId = 1;
/// Number of selectable vibrant toy-box accent colors.
pub const PLAYER_COLOR_COUNT: usize = 8;
/// Maximum player display name length in Unicode scalar values.
pub const MAX_PLAYER_NAME_LEN: usize = 24;
/// Number of equippable gear slots replicated per player.
pub const GEAR_SLOT_COUNT: usize = 5;
/// Sentinel value representing an empty gear slot in [`PlayerAppearance::equipped_gear`].
pub const EMPTY_GEAR_SLOT: u16 = u16::MAX;
/// Sentinel value representing an unknown/unset island landmark ID (`0` is `LandmarkId::FireLookout`).
pub const UNKNOWN_LANDMARK_ID: u8 = u8::MAX;
/// Maximum Chaos points allowed in a single replicated [`GameplayNetEvent::ChaosScored`] packet.
pub const MAX_CHAOS_EVENT_POINTS: u32 = 50_000;
/// Minimum radius (`m`) allowed for a replicated [`GameplayNetEvent::WorldRadialImpulse`].
pub const MIN_RADIAL_IMPULSE_RADIUS_M: f32 = 0.5;
/// Maximum radius (`m`) allowed for a replicated [`GameplayNetEvent::WorldRadialImpulse`].
pub const MAX_RADIAL_IMPULSE_RADIUS_M: f32 = 40.0;
/// Maximum impulse power (`m/s`) allowed for a replicated [`GameplayNetEvent::WorldRadialImpulse`].
pub const MAX_RADIAL_IMPULSE_POWER_MPS: f32 = 48.0;
/// Maximum tackle launch impulse velocity (`m/s`) allowed on wire and remote rig replay.
pub const TACKLE_MAX_IMPULSE_MPS: f32 = 24.0;
/// Generous latency-tolerant proximity radius (`m`) enforced by the host when relaying tackles.
pub const TACKLE_MAX_SYNC_DIST_M: f32 = 8.0;
/// Canonical minimum visual scale multiplier shared by wire decode and remote ferret rendering.
pub const REMOTE_SCALE_MIN: f32 = 0.25;
/// Canonical maximum visual scale multiplier shared by wire decode and remote ferret rendering.
pub const REMOTE_SCALE_MAX: f32 = 4.5;
/// Maximum elevator shaft states packed into one MTU-safe `ElevatorStatesSync` datagram.
pub const MAX_ELEVATOR_SYNC_ENTRIES: usize = 32;
/// Number of episodic biome mood slots replicated in [`StoryWorldNetSnapshot`].
pub const STORY_MOOD_COUNT: usize = 4;
/// Maximum valid serialized `StoryWorldNetSnapshot::phase` value (`11 = PostGameSandbox`).
pub const MAX_STORY_PHASE_CODE: u8 = 11;
/// Maximum valid serialized `StoryWorldNetSnapshot::biome_moods` entry (`2 = Celebration`).
pub const MAX_BIOME_MOOD_CODE: u8 = 2;
/// Maximum valid serialized `StoryWorldNetSnapshot::hoard_den_stage` value (`0..=4`).
pub const MAX_HOARD_DEN_STAGE: u8 = 4;
/// Maximum valid serialized `ElevatorNetState::phase` value (`5 = WaitingForFloorLoad`).
pub const MAX_ELEVATOR_PHASE_CODE: u8 = 5;

/// Converts a `0xRRGGBB` sRGB hex literal into normalized `[r, g, b]` floats (`0.0..=1.0`).
#[inline]
const fn rgb_hex(hex: u32) -> [f32; 3] {
    let r = ((hex >> 16) & 0xFF) as f32 / 255.0;
    let g = ((hex >> 8) & 0xFF) as f32 / 255.0;
    let b = (hex & 0xFF) as f32 / 255.0;
    [r, g, b]
}

/// Distinct vibrant toy-box accent colors matching Frizzy Foe's palette.
pub const PLAYER_COLOR_RGB: [[f32; 3]; PLAYER_COLOR_COUNT] = [
    rgb_hex(0xF7BC28), // Golden Yellow
    rgb_hex(0xFF7F24), // Tangerine
    rgb_hex(0xEC427E), // Berry Pink
    rgb_hex(0x1AB5BE), // Candy Teal
    rgb_hex(0x4FC427), // Candy Lime
    rgb_hex(0x9452EA), // Candy Purple
    rgb_hex(0xF53038), // Coral Red
    rgb_hex(0x3B9EFF), // Sky Blue
];

/// Clamps or wraps a color index safely into `0..PLAYER_COLOR_COUNT`.
#[inline]
pub const fn clamp_color_idx(color_idx: u8) -> u8 {
    (color_idx as usize % PLAYER_COLOR_COUNT) as u8
}

/// Session-unique identifier assigned by the host (`HOST_PLAYER_ID == 1`).
pub type PlayerId = u16;

/// Lifecycle role of a local [`MultiplayerSession`].
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum SessionRole {
    /// Local single-player session; no game socket bound.
    #[default]
    Offline,
    /// Authoritative relay host accepting incoming UDP clients.
    Host,
    /// Client actively awaiting `JoinAccept` / `JoinReject` handshake.
    Connecting,
    /// Connected client communicating through the host.
    Client,
}

/// Replicated visual identity for a player ferret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerAppearance {
    /// Sanitized display name (at most [`MAX_PLAYER_NAME_LEN`] characters).
    pub name: String,
    /// Index into [`PLAYER_COLOR_RGB`].
    pub color_idx: u8,
    /// Equipped gear item indices (`u16::MAX` sentinel for empty slot).
    pub equipped_gear: [u16; GEAR_SLOT_COUNT],
}

impl Default for PlayerAppearance {
    fn default() -> Self {
        Self {
            name: "Ferret".to_string(),
            color_idx: 0,
            equipped_gear: [EMPTY_GEAR_SLOT; GEAR_SLOT_COUNT],
        }
    }
}

impl PlayerAppearance {
    /// Returns a normalized copy with sanitized name and valid color index.
    pub fn sanitized(&self) -> Self {
        Self {
            name: sanitize_player_name(&self.name),
            color_idx: clamp_color_idx(self.color_idx),
            equipped_gear: self.equipped_gear,
        }
    }
}

/// Compact bitfield of replicated ferret locomotion, pose, and gear states.
///
/// Bit ordering is shared directly with the remote ferret rig builder.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct FerretStateFlags(pub u16);

impl FerretStateFlags {
    /// Bit 0: Grounded on floor surface.
    pub const ON_FLOOR: u16 = 1 << 0;
    /// Bit 1: Crouching / low slink posture.
    pub const CROUCHING: u16 = 1 << 1;
    /// Bit 2: Sprinting speed tier active.
    pub const SPRINTING: u16 = 1 << 2;
    /// Bit 3: Partially submerged / swimming in water.
    pub const IN_WATER: u16 = 1 << 3;
    /// Bit 4: Fully submerged underwater.
    pub const UNDERWATER: u16 = 1 << 4;
    /// Bit 5: Full ragdoll physics active.
    pub const RAGDOLL: u16 = 1 << 5;
    /// Bit 6: Grabbing / biting a prop or surface.
    pub const GRABBING: u16 = 1 << 6;
    /// Bit 7: Mounted on a vehicle or rideable prop.
    pub const MOUNTED: u16 = 1 << 7;
    /// Bit 8: Airborne flip / spin state active.
    pub const AIR_FLIPPED: u16 = 1 << 8;
    /// Bit 9: Jetpack thrusting active.
    pub const JETPACK: u16 = 1 << 9;
    /// Bit 10: Belly/slide locomotion active.
    pub const SLIDING: u16 = 1 << 10;
    /// Bit 11: Glider deployed.
    pub const GLIDER: u16 = 1 << 11;
    /// Bit 12: Skates equipped and active.
    pub const HAS_SKATES: u16 = 1 << 12;

    /// Returns `true` when all bits in `mask` are set.
    #[inline]
    pub const fn has(self, mask: u16) -> bool {
        (self.0 & mask) == mask
    }

    /// Returns a copy with `mask` bits enabled or cleared.
    #[inline]
    pub const fn with(self, mask: u16, enabled: bool) -> Self {
        if enabled {
            Self(self.0 | mask)
        } else {
            Self(self.0 & !mask)
        }
    }
}

/// Unreliable high-frequency (20 Hz) kinematic & animation snapshot of a player ferret.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct FerretNetSnapshot {
    /// World position in metres `[x, y, z]`.
    pub pos_m: [f32; 3],
    /// Linear velocity in metres/second `[vx, vy, vz]`.
    pub vel_mps: [f32; 3],
    /// Heading yaw angle in radians.
    pub yaw_rad: f32,
    /// Discrete locomotion/gear/state flags.
    pub flags: FerretStateFlags,
    /// Remaining attack/swipe animation timer in seconds.
    pub attack_timer_secs: f32,
    /// Remaining dook vocalization timer in seconds.
    pub dook_timer_secs: f32,
    /// Fur wetness fraction (`0.0..=1.0`).
    pub fur_wetness: f32,
    /// Uniform visual scale multiplier (typically `1.0`).
    pub visual_scale: f32,
    /// Ragdoll body orientation quaternion `[x, y, z, w]`.
    pub ragdoll_rot_quat: [f32; 4],
    /// Current island landmark identifier ([`UNKNOWN_LANDMARK_ID`] if none/unknown).
    pub landmark_id: u8,
}

impl Default for FerretNetSnapshot {
    fn default() -> Self {
        Self {
            pos_m: [0.0; 3],
            vel_mps: [0.0; 3],
            yaw_rad: 0.0,
            flags: FerretStateFlags::default(),
            attack_timer_secs: 0.0,
            dook_timer_secs: 0.0,
            fur_wetness: 0.0,
            visual_scale: 1.0,
            ragdoll_rot_quat: [0.0, 0.0, 0.0, 1.0],
            landmark_id: UNKNOWN_LANDMARK_ID,
        }
    }
}

/// Compact Host-authoritative story, barrier, hoard den, climax, and collectible mirror
/// replicated on join and on progression transitions (`20` bytes on the wire).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct StoryWorldNetSnapshot {
    /// Macro story phase (`0=Onboarding, 1=EpisodePlay, 2=PreClimaxReveal, 3..=10=Climax(1..=8), 11=PostGameSandbox`).
    pub phase: u8,
    /// Per-episode mood code (`0=Order, 1=Madness, 2=Celebration`).
    pub biome_moods: [u8; STORY_MOOD_COUNT],
    /// Main Hoard Den visual stage (`0..=4`).
    pub hoard_den_stage: u8,
    /// Bitmask of opened episodic barrier gates.
    pub episode_barrier_mask: u8,
    /// Bitmask of Observation Dome climax set-piece states.
    pub climax_flags: u8,
    /// Bitmask of collected story Shinies (bits `0..4`).
    pub shinies_collected_mask: u8,
    /// Bitmask of deposited story Shinies (bits `0..4`).
    pub shinies_deposited_mask: u8,
    /// Bitmask of discovered/collected golden trophies (bits `0..30`).
    pub trophies_mask: u32,
    /// Bitmask of cleared aerial stunt rings (bits `0..24`).
    pub rings_mask: u32,
    /// Bitmask of discovered secret relics (bits `0..12`).
    pub secrets_mask: u16,
}

impl StoryWorldNetSnapshot {
    /// Returns a clamped copy guaranteed to hold valid enum codes.
    pub const fn sanitized(self) -> Self {
        Self {
            phase: if self.phase <= MAX_STORY_PHASE_CODE {
                self.phase
            } else {
                MAX_STORY_PHASE_CODE
            },
            biome_moods: [
                if self.biome_moods[0] <= MAX_BIOME_MOOD_CODE {
                    self.biome_moods[0]
                } else {
                    0
                },
                if self.biome_moods[1] <= MAX_BIOME_MOOD_CODE {
                    self.biome_moods[1]
                } else {
                    0
                },
                if self.biome_moods[2] <= MAX_BIOME_MOOD_CODE {
                    self.biome_moods[2]
                } else {
                    0
                },
                if self.biome_moods[3] <= MAX_BIOME_MOOD_CODE {
                    self.biome_moods[3]
                } else {
                    0
                },
            ],
            hoard_den_stage: if self.hoard_den_stage <= MAX_HOARD_DEN_STAGE {
                self.hoard_den_stage
            } else {
                MAX_HOARD_DEN_STAGE
            },
            episode_barrier_mask: self.episode_barrier_mask,
            climax_flags: self.climax_flags,
            shinies_collected_mask: self.shinies_collected_mask & 0x0F,
            shinies_deposited_mask: self.shinies_deposited_mask & 0x0F,
            trophies_mask: self.trophies_mask,
            rings_mask: self.rings_mask,
            secrets_mask: self.secrets_mask,
        }
    }
}

/// Compact Host-authoritative state sample for a single building elevator shaft (`12` bytes on wire).
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct ElevatorNetState {
    /// Canonical building index matching `ElevatorRuntimeController`.
    pub building_idx: u16,
    /// Current cab elevation in metres.
    pub cab_y_m: f32,
    /// Door open fraction (`0.0 = closed, 1.0 = open`).
    pub door_open_frac: f32,
    /// Current destination floor index.
    pub target_floor: u8,
    /// Encoded `ElevatorPhase` (`0..=5`).
    pub phase: u8,
}

impl ElevatorNetState {
    /// Returns a clamped copy guaranteed to hold finite values and valid phase/door bounds.
    pub fn sanitized(self) -> Self {
        Self {
            building_idx: self.building_idx,
            cab_y_m: if self.cab_y_m.is_finite() {
                self.cab_y_m
            } else {
                0.0
            },
            door_open_frac: if self.door_open_frac.is_finite() {
                self.door_open_frac.clamp(0.0, 1.0)
            } else {
                0.0
            },
            target_floor: self.target_floor,
            phase: self.phase.min(MAX_ELEVATOR_PHASE_CODE),
        }
    }
}

/// Reliable gameplay event replicated across peers via host relay.
#[derive(Clone, Debug, PartialEq)]
pub enum GameplayNetEvent {
    /// Ferret dook vocalization emitted at world position.
    Dook {
        /// World position in metres `[x, y, z]`.
        pos_m: [f32; 3],
    },
    /// Chaos points scored by a peer.
    ChaosScored {
        /// Points awarded.
        points: u32,
        /// Short HUD label describing the stunt/mayhem action.
        label: String,
    },
    /// Radial physics impulse triggered in the world (explosion, slam, gadget).
    WorldRadialImpulse {
        /// Blast center in metres `[x, y, z]`.
        center_m: [f32; 3],
        /// Effect radius in metres.
        radius_m: f32,
        /// Peak impulse velocity delta in metres/second.
        power_mps: f32,
    },
    /// Direct tackle/bump impulse directed at another player.
    PlayerTackle {
        /// Recipient player identifier.
        target_id: PlayerId,
        /// Velocity impulse in metres/second `[vx, vy, vz]`.
        impulse_vel_mps: [f32; 3],
    },
    /// Gear ability activation visual/audio cue.
    AbilityTriggered {
        /// Gear item index that was triggered.
        gear_idx: u16,
        /// World position in metres `[x, y, z]`.
        pos_m: [f32; 3],
        /// Facing yaw angle in radians.
        yaw_rad: f32,
    },
}

/// Lightweight summary of a connected peer for events and logs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PeerSummary {
    /// Unique player identifier.
    pub id: PlayerId,
    /// Sanitized player display name.
    pub name: String,
    /// Operating system platform tag (e.g. `"Linux"`, `"Windows"`).
    pub platform_tag: String,
    /// Index into [`PLAYER_COLOR_RGB`].
    pub color_idx: u8,
    /// True when this peer is the session host.
    pub is_host: bool,
    /// Smoothed round-trip ping latency in milliseconds.
    pub ping_ms: u16,
    /// Last reported island landmark identifier.
    pub landmark_id: u8,
}

/// Discovered LAN host entry received on [`LAN_DISCOVERY_PORT`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanSessionEntry {
    /// Host display name.
    pub host_name: String,
    /// Host game version string (e.g. `"0.1.0"`).
    pub host_game_version: String,
    /// Host operating system platform tag.
    pub host_platform: String,
    /// Host wire protocol version.
    pub protocol_version: u8,
    /// True when protocol version, game version, and content hash match the local build.
    pub is_compatible: bool,
    /// IPv4 socket address string (`"IP:port"`).
    pub addr_str: String,
    /// Crockford Base32 join code (`FRIZ-XXXX-XXXX-XXXX`).
    pub join_code: String,
    /// Current connected player count including the host.
    pub player_count: u8,
    /// Maximum allowed players in the session.
    pub max_players: u8,
    /// Timestamp in milliseconds when the most recent beacon arrived.
    pub last_seen_ms: u64,
}

/// Smoothed render-ready pose and appearance for a remote player ferret.
#[derive(Clone, Debug)]
pub struct InterpolatedRemoteFerret {
    /// Remote peer identifier.
    pub player_id: PlayerId,
    /// Current replicated appearance.
    pub appearance: PlayerAppearance,
    /// Smoothed world position in metres `[x, y, z]`.
    pub pos_m: [f32; 3],
    /// Latest reported velocity in metres/second `[vx, vy, vz]`.
    pub vel_mps: [f32; 3],
    /// Smoothed heading yaw angle in radians.
    pub yaw_rad: f32,
    /// Latest discrete locomotion/gear flags.
    pub flags: FerretStateFlags,
    /// Remaining attack timer in seconds.
    pub attack_timer_secs: f32,
    /// Remaining dook timer in seconds.
    pub dook_timer_secs: f32,
    /// Smoothed fur wetness fraction (`0.0..=1.0`).
    pub fur_wetness: f32,
    /// Smoothed visual scale multiplier.
    pub visual_scale: f32,
    /// Smoothed normalized ragdoll quaternion `[x, y, z, w]`.
    pub ragdoll_rot_quat: [f32; 4],
    /// Current island landmark identifier.
    pub landmark_id: u8,
}

/// Single row in the multiplayer roster UI snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MultiplayerRosterRow {
    /// Player identifier.
    pub id: PlayerId,
    /// Display name.
    pub name: String,
    /// Operating system platform tag (e.g. `"Linux"`, `"Windows"`).
    pub platform_tag: String,
    /// Index into [`PLAYER_COLOR_RGB`].
    pub color_idx: u8,
    /// True for the local player row.
    pub is_local: bool,
    /// True for the session host row.
    pub is_host: bool,
    /// Round-trip latency in milliseconds (`0` for local/host self row).
    pub ping_ms: u16,
    /// Last reported landmark identifier.
    pub landmark_id: u8,
}

/// Complete UI-facing view of the multiplayer session state.
#[derive(Clone, Debug, Default)]
pub struct MultiplayerUiSnapshot {
    /// Current session role.
    pub role: SessionRole,
    /// Local game version string from `Cargo.toml`.
    pub game_version: String,
    /// Local wire protocol version.
    pub protocol_version: u8,
    /// Local content compatibility hash.
    pub content_compat_hash: u32,
    /// Local OS platform tag.
    pub local_platform: String,
    /// Local player identifier (`0` while offline/connecting).
    pub local_id: PlayerId,
    /// Local sanitized display name.
    pub local_name: String,
    /// Local color index into [`PLAYER_COLOR_RGB`].
    pub local_color_idx: u8,
    /// Host display name.
    pub host_name: String,
    /// Locally bound UDP port when hosting or connecting/connected.
    pub bound_port: Option<u16>,
    /// Reachable LAN address string (`"IP:port"`) when hosting/connected.
    pub lan_addr_str: String,
    /// Shareable join code (`FRIZ-XXXX-XXXX-XXXX`).
    pub join_code: String,
    /// Session maximum player capacity.
    pub max_players: u8,
    /// Client round-trip ping to host in milliseconds.
    pub ping_ms: u16,
    /// Short human-readable connection status label.
    pub status_text: String,
    /// Most recent error message (empty when nominal).
    pub last_error: String,
    /// Active session roster sorted host-first, then ascending ID.
    pub roster: Vec<MultiplayerRosterRow>,
    /// Recently discovered LAN sessions.
    pub lan_sessions: Vec<LanSessionEntry>,
}

/// Discrete event emitted by [`MultiplayerSession::poll`].
#[derive(Clone, Debug)]
pub enum NetSessionEvent {
    /// Client handshake completed and session is live.
    Connected {
        /// Assigned player ID for this client.
        local_id: PlayerId,
        /// Host display name.
        host_name: String,
    },
    /// Session ended (voluntary, kicked, host left, or timed out).
    Disconnected {
        /// Human-readable disconnect reason.
        reason: String,
    },
    /// A new peer joined the session.
    PeerJoined {
        /// Joined peer summary.
        peer: PeerSummary,
    },
    /// An existing peer left or was kicked/timed out.
    PeerLeft {
        /// Departed peer ID.
        id: PlayerId,
        /// Departed peer display name.
        name: String,
        /// Departure reason.
        reason: String,
    },
    /// A remote peer updated its display name, color, or equipped gear.
    PeerAppearanceChanged {
        /// Peer identifier.
        id: PlayerId,
        /// Updated sanitized appearance.
        appearance: PlayerAppearance,
    },
    /// A reliable gameplay event arrived from a remote peer.
    Gameplay {
        /// Originating peer ID (preserved across host relay).
        from_id: PlayerId,
        /// Event payload.
        event: GameplayNetEvent,
    },
    /// Host authoritative world clock synchronization sample.
    WorldClockSync {
        /// Host world clock in seconds.
        world_secs: f64,
    },
    /// Host authoritative story/barrier/hoard/climax/collectible snapshot (client receives).
    WorldStateSync {
        /// Mirrored world state payload.
        state: StoryWorldNetSnapshot,
    },
    /// Host authoritative batch of active elevator shaft states (client receives).
    ElevatorStatesSync {
        /// Replicated elevator shafts.
        states: Vec<ElevatorNetState>,
    },
    /// Client requested an elevator floor call/destination (host receives).
    ElevatorCallRequest {
        /// Originating peer ID.
        from_id: PlayerId,
        /// Target building index.
        building_idx: u16,
        /// Requested floor index.
        floor_idx: u8,
    },
    /// Outgoing join attempt failed (rejected, timed out, or unresolvable).
    ConnectionFailed {
        /// Human-readable failure reason.
        reason: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn content_compat_hash_is_deterministic_and_sensitive() {
        let base = compute_content_compat_hash(150, 33, 45);
        assert_eq!(base, compute_content_compat_hash(150, 33, 45));
        assert_ne!(base, compute_content_compat_hash(151, 33, 45));
        assert_ne!(base, compute_content_compat_hash(150, 34, 45));
        assert_ne!(base, compute_content_compat_hash(150, 33, 46));
        assert_eq!(content_compat_hash(), CONTENT_COMPAT_HASH);

        // Full catalog hash differs from counts-only hash and is sensitive to catalog contents.
        assert_ne!(CONTENT_COMPAT_HASH, base);
        let mut swapped_props = crate::physics::props::ALL_PROP_KINDS;
        swapped_props.swap(0, 1);
        let swapped_hash = compute_full_content_compat_hash(
            &crate::player::gear::GEAR_CATALOG,
            &crate::world::landmarks::LANDMARKS,
            &swapped_props,
        );
        assert_ne!(CONTENT_COMPAT_HASH, swapped_hash);
    }

    #[test]
    fn godot_project_version_matches_cargo_version() {
        let project_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("godot")
            .join("project.godot");
        let text = std::fs::read_to_string(&project_path)
            .expect("read godot/project.godot");
        let version_line = text
            .lines()
            .find(|line| line.trim_start().starts_with("config/version="))
            .expect("godot/project.godot must define config/version=\"...\" matching Cargo.toml");
        let parsed = version_line
            .split_once('=')
            .map(|(_, v)| v.trim().trim_matches('"'))
            .expect("valid config/version assignment");
        assert_eq!(
            parsed, GAME_VERSION,
            "godot/project.godot config/version must match rust/Cargo.toml version"
        );
    }
}
