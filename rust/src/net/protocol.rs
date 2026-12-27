//! Versioned binary UDP wire protocol encoder and bounds-checked decoder for Frizzy Foe.
//!
//! Pure Rust (Godot-free) and unit-tested directly under `cargo test`.
//! All multi-byte fields use fixed-width little-endian IEEE-754 byte order with zero
//! pointer-sized (`usize`/`isize`) values on the wire. Decoders never panic on truncated,
//! oversized, corrupt, or non-finite packets.

use crate::net::{
    ElevatorNetState, FerretNetSnapshot, FerretStateFlags, GEAR_SLOT_COUNT, GameplayNetEvent,
    MAX_CHAOS_EVENT_POINTS, MAX_ELEVATOR_SYNC_ENTRIES, MAX_PLAYERS, MAX_RADIAL_IMPULSE_POWER_MPS,
    MAX_RADIAL_IMPULSE_RADIUS_M, MIN_RADIAL_IMPULSE_RADIUS_M, PlayerAppearance, PlayerId,
    REMOTE_SCALE_MAX, REMOTE_SCALE_MIN, STORY_MOOD_COUNT, StoryWorldNetSnapshot,
    TACKLE_MAX_IMPULSE_MPS, clamp_color_idx, sanitize_player_name, sanitize_short_tag,
    sanitize_short_text,
};
use crate::player::gear::GEAR_CATALOG;

/// Fixed 4-byte packet magic header (`"FRZN"`).
pub const PACKET_MAGIC: [u8; 4] = *b"FRZN";
/// Wire protocol version; mismatched versions receive an explicit `JoinReject`.
pub const PROTOCOL_VERSION: u8 = 1;
/// Conservative UDP payload ceiling to stay below standard Ethernet MTU.
pub const MAX_PACKET_BYTES: usize = 1200;

const HEADER_BYTES: usize = 6; // 4B magic + 1B version + 1B msg_type
const MAX_NAME_BYTES: usize = 96;
const MAX_VERSION_BYTES: usize = 32;
const MAX_PLATFORM_BYTES: usize = 24;
const MAX_REASON_BYTES: usize = 220;
const MAX_LABEL_BYTES: usize = 64;

const MSG_JOIN_REQUEST: u8 = 1;
const MSG_JOIN_ACCEPT: u8 = 2;
const MSG_JOIN_REJECT: u8 = 3;
const MSG_LEAVE: u8 = 4;
const MSG_KICK: u8 = 5;
const MSG_PEER_JOINED: u8 = 6;
const MSG_PEER_LEFT: u8 = 7;
const MSG_APPEARANCE_UPDATE: u8 = 8;
const MSG_SNAPSHOT: u8 = 9;
const MSG_EVENT: u8 = 10;
const MSG_RELIABLE_ACK: u8 = 11;
const MSG_PING: u8 = 12;
const MSG_PONG: u8 = 13;
const MSG_WORLD_CLOCK_SYNC: u8 = 14;
const MSG_LAN_BEACON: u8 = 15;
const MSG_WORLD_STATE_SYNC: u8 = 16;
const MSG_ELEVATOR_STATES_SYNC: u8 = 17;
const MSG_ELEVATOR_CALL_REQUEST: u8 = 18;

const EVT_DOOK: u8 = 1;
const EVT_CHAOS_SCORED: u8 = 2;
const EVT_WORLD_RADIAL_IMPULSE: u8 = 3;
const EVT_PLAYER_TACKLE: u8 = 4;
const EVT_ABILITY_TRIGGERED: u8 = 5;

/// Roster entry bundled inside [`NetPacket::JoinAccept`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JoinRosterEntry {
    /// Unique player identifier.
    pub id: PlayerId,
    /// Operating system platform tag (e.g. `"Linux"`, `"Windows"`).
    pub platform_tag: String,
    /// Player visual appearance.
    pub appearance: PlayerAppearance,
    /// Current landmark identifier.
    pub landmark_id: u8,
}

/// Decoded UDP protocol packet.
#[derive(Clone, Debug, PartialEq)]
pub enum NetPacket {
    /// Client -> Host handshake request.
    JoinRequest {
        /// Random client attempt nonce matched by `JoinAccept`/`JoinReject`.
        nonce: u32,
        /// Client game version string (e.g. `"0.1.0"`).
        game_version: String,
        /// Client content compatibility hash.
        content_compat_hash: u32,
        /// Client OS platform tag.
        platform_tag: String,
        /// Initial player appearance.
        appearance: PlayerAppearance,
    },
    /// Host -> Client handshake acceptance with full current roster.
    JoinAccept {
        /// Echoed request nonce.
        nonce: u32,
        /// Assigned player ID for the joining client.
        assigned_id: PlayerId,
        /// Host sanitized display name.
        host_name: String,
        /// Host game version string.
        host_game_version: String,
        /// Host OS platform tag.
        host_platform: String,
        /// Host content compatibility hash.
        content_compat_hash: u32,
        /// Host world clock in seconds.
        world_secs: f64,
        /// Existing players already in the session (including host).
        roster: Vec<JoinRosterEntry>,
    },
    /// Host -> Client handshake rejection.
    JoinReject {
        /// Echoed request nonce.
        nonce: u32,
        /// Human-readable rejection reason.
        reason: String,
    },
    /// Graceful departure notification.
    Leave {
        /// Sender player ID.
        sender_id: PlayerId,
        /// Optional departure reason.
        reason: String,
    },
    /// Host -> Client forced removal notice.
    Kick {
        /// Kick reason string.
        reason: String,
    },
    /// Host -> Clients notice that a new peer joined.
    PeerJoined {
        /// New peer identifier.
        id: PlayerId,
        /// Peer OS platform tag.
        platform_tag: String,
        /// New peer appearance.
        appearance: PlayerAppearance,
        /// Initial landmark identifier.
        landmark_id: u8,
    },
    /// Host -> Clients notice that an existing peer departed.
    PeerLeft {
        /// Departed peer identifier.
        id: PlayerId,
        /// Departure reason.
        reason: String,
    },
    /// Reliable appearance/gear update (relayed by host to other clients).
    AppearanceUpdate {
        /// Per-link monotonic reliable sequence number.
        seq: u32,
        /// Originating player ID.
        id: PlayerId,
        /// Updated appearance.
        appearance: PlayerAppearance,
    },
    /// Unreliable 20 Hz ferret kinematics/state snapshot.
    Snapshot {
        /// Monotonic snapshot sequence number.
        seq: u32,
        /// Originating player ID.
        sender_id: PlayerId,
        /// Snapshot payload.
        snap: FerretNetSnapshot,
    },
    /// Reliable gameplay event (relayed by host to other clients).
    Event {
        /// Per-link monotonic reliable sequence number.
        seq: u32,
        /// Originating player ID.
        from_id: PlayerId,
        /// Event payload.
        event: GameplayNetEvent,
    },
    /// Acknowledgment for a reliable `AppearanceUpdate` or `Event`.
    ReliableAck {
        /// Acknowledged reliable sequence number.
        seq: u32,
    },
    /// Round-trip latency probe.
    Ping {
        /// Sender ID (`HOST_PLAYER_ID` when sent by host).
        sender_id: PlayerId,
        /// Probe nonce.
        nonce: u32,
        /// Sender monotonic timestamp in seconds.
        sent_secs: f64,
    },
    /// Latency probe response echoing sender timestamp.
    Pong {
        /// Responder player ID.
        sender_id: PlayerId,
        /// Echoed probe nonce.
        nonce: u32,
        /// Echoed timestamp in seconds.
        echoed_sent_secs: f64,
    },
    /// Host -> Clients authoritative world clock sync.
    WorldClockSync {
        /// Host world clock in seconds.
        world_secs: f64,
    },
    /// Host -> Clients compact authoritative story, barrier, hoard, climax, and collectible mirror.
    WorldStateSync {
        /// Mirrored world state payload.
        state: StoryWorldNetSnapshot,
    },
    /// Host -> Clients compact batch of active elevator shaft states.
    ElevatorStatesSync {
        /// Replicated elevator shafts (at most [`MAX_ELEVATOR_SYNC_ENTRIES`]).
        states: Vec<ElevatorNetState>,
    },
    /// Client -> Host elevator floor call/destination request.
    ElevatorCallRequest {
        /// Target building index.
        building_idx: u16,
        /// Requested floor index.
        floor_idx: u8,
    },
    /// Host -> LAN broadcast lobby advertisement.
    LanBeacon {
        /// Random host-session identifier to deduplicate loopback + broadcast copies.
        host_instance_id: u32,
        /// Host display name.
        host_name: String,
        /// Host game version string.
        game_version: String,
        /// Host content compatibility hash.
        content_compat_hash: u32,
        /// Host OS platform tag.
        host_platform: String,
        /// Game UDP port to connect to.
        game_port: u16,
        /// Current player count including host.
        player_count: u8,
        /// Maximum player capacity.
        max_players: u8,
    },
}

fn push_str(out: &mut Vec<u8>, text: &str, max_bytes: usize) -> Result<(), String> {
    let mut end = text.len().min(max_bytes);
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    let slice = &text.as_bytes()[..end];
    let len = u16::try_from(slice.len()).map_err(|_| "string too long".to_string())?;
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(slice);
    Ok(())
}

fn push_f32(out: &mut Vec<u8>, val: f32) {
    let safe = if val.is_finite() { val } else { 0.0 };
    out.extend_from_slice(&safe.to_le_bytes());
}

fn push_f64(out: &mut Vec<u8>, val: f64) {
    let safe = if val.is_finite() { val } else { 0.0 };
    out.extend_from_slice(&safe.to_le_bytes());
}

fn push_vec3(out: &mut Vec<u8>, v: [f32; 3]) {
    push_f32(out, v[0]);
    push_f32(out, v[1]);
    push_f32(out, v[2]);
}

fn push_appearance(out: &mut Vec<u8>, appearance: &PlayerAppearance) -> Result<(), String> {
    let clean_name = sanitize_player_name(&appearance.name);
    push_str(out, &clean_name, MAX_NAME_BYTES)?;
    out.push(clamp_color_idx(appearance.color_idx));
    for slot in appearance.equipped_gear {
        out.extend_from_slice(&slot.to_le_bytes());
    }
    Ok(())
}

fn push_snapshot(out: &mut Vec<u8>, snap: &FerretNetSnapshot) {
    push_vec3(out, snap.pos_m);
    push_vec3(out, snap.vel_mps);
    push_f32(out, snap.yaw_rad);
    out.extend_from_slice(&snap.flags.0.to_le_bytes());
    push_f32(out, snap.attack_timer_secs);
    push_f32(out, snap.dook_timer_secs);
    push_f32(out, snap.fur_wetness);
    push_f32(out, snap.visual_scale);
    for q in snap.ragdoll_rot_quat {
        push_f32(out, q);
    }
    out.push(snap.landmark_id);
}

/// Clamps a finite tackle impulse vector so its magnitude never exceeds [`TACKLE_MAX_IMPULSE_MPS`].
/// Non-finite inputs return `[0.0, 0.0, 0.0]`.
pub fn clamp_tackle_impulse(imp: [f32; 3]) -> [f32; 3] {
    if !imp[0].is_finite() || !imp[1].is_finite() || !imp[2].is_finite() {
        return [0.0, 0.0, 0.0];
    }
    let mag_sq = imp[0] * imp[0] + imp[1] * imp[1] + imp[2] * imp[2];
    let max_sq = TACKLE_MAX_IMPULSE_MPS * TACKLE_MAX_IMPULSE_MPS;
    if mag_sq > max_sq && mag_sq.is_finite() {
        let scale = TACKLE_MAX_IMPULSE_MPS / mag_sq.sqrt();
        [imp[0] * scale, imp[1] * scale, imp[2] * scale]
    } else if mag_sq.is_finite() {
        imp
    } else {
        [0.0, 0.0, 0.0]
    }
}

/// Validates and clamps a [`GameplayNetEvent`] using canonical wire safety bounds.
/// Returns `None` if the event references an invalid gear catalog index or non-finite coordinates.
pub fn sanitize_event_payload(event: &GameplayNetEvent) -> Option<GameplayNetEvent> {
    let finite3 = |v: [f32; 3]| v[0].is_finite() && v[1].is_finite() && v[2].is_finite();
    match event {
        GameplayNetEvent::Dook { pos_m } => finite3(*pos_m).then_some(GameplayNetEvent::Dook { pos_m: *pos_m }),
        GameplayNetEvent::ChaosScored { points, label } => Some(GameplayNetEvent::ChaosScored {
            points: (*points).min(MAX_CHAOS_EVENT_POINTS),
            label: sanitize_short_text(label, MAX_LABEL_BYTES),
        }),
        GameplayNetEvent::WorldRadialImpulse {
            center_m,
            radius_m,
            power_mps,
        } => {
            if !finite3(*center_m) || !radius_m.is_finite() || !power_mps.is_finite() {
                return None;
            }
            Some(GameplayNetEvent::WorldRadialImpulse {
                center_m: *center_m,
                radius_m: radius_m.clamp(MIN_RADIAL_IMPULSE_RADIUS_M, MAX_RADIAL_IMPULSE_RADIUS_M),
                power_mps: power_mps.clamp(0.0, MAX_RADIAL_IMPULSE_POWER_MPS),
            })
        }
        GameplayNetEvent::PlayerTackle {
            target_id,
            impulse_vel_mps,
        } => {
            if !finite3(*impulse_vel_mps) {
                return None;
            }
            Some(GameplayNetEvent::PlayerTackle {
                target_id: *target_id,
                impulse_vel_mps: clamp_tackle_impulse(*impulse_vel_mps),
            })
        }
        GameplayNetEvent::AbilityTriggered {
            gear_idx,
            pos_m,
            yaw_rad,
        } => {
            if usize::from(*gear_idx) >= GEAR_CATALOG.len()
                || !finite3(*pos_m)
                || !yaw_rad.is_finite()
            {
                return None;
            }
            Some(GameplayNetEvent::AbilityTriggered {
                gear_idx: *gear_idx,
                pos_m: *pos_m,
                yaw_rad: *yaw_rad,
            })
        }
    }
}

fn push_event(out: &mut Vec<u8>, event: &GameplayNetEvent) -> Result<(), String> {
    let safe = sanitize_event_payload(event)
        .ok_or_else(|| "invalid gameplay event payload".to_string())?;
    match safe {
        GameplayNetEvent::Dook { pos_m } => {
            out.push(EVT_DOOK);
            push_vec3(out, pos_m);
        }
        GameplayNetEvent::ChaosScored { points, label } => {
            out.push(EVT_CHAOS_SCORED);
            out.extend_from_slice(&points.to_le_bytes());
            push_str(out, &label, MAX_LABEL_BYTES)?;
        }
        GameplayNetEvent::WorldRadialImpulse {
            center_m,
            radius_m,
            power_mps,
        } => {
            out.push(EVT_WORLD_RADIAL_IMPULSE);
            push_vec3(out, center_m);
            push_f32(out, radius_m);
            push_f32(out, power_mps);
        }
        GameplayNetEvent::PlayerTackle {
            target_id,
            impulse_vel_mps,
        } => {
            out.push(EVT_PLAYER_TACKLE);
            out.extend_from_slice(&target_id.to_le_bytes());
            push_vec3(out, impulse_vel_mps);
        }
        GameplayNetEvent::AbilityTriggered {
            gear_idx,
            pos_m,
            yaw_rad,
        } => {
            out.push(EVT_ABILITY_TRIGGERED);
            out.extend_from_slice(&gear_idx.to_le_bytes());
            push_vec3(out, pos_m);
            push_f32(out, yaw_rad);
        }
    }
    Ok(())
}

fn push_story_world_state(out: &mut Vec<u8>, raw: StoryWorldNetSnapshot) {
    let st = raw.sanitized();
    out.push(st.phase);
    out.extend_from_slice(&st.biome_moods);
    out.push(st.hoard_den_stage);
    out.push(st.episode_barrier_mask);
    out.push(st.climax_flags);
    out.push(st.shinies_collected_mask);
    out.push(st.shinies_deposited_mask);
    out.extend_from_slice(&st.trophies_mask.to_le_bytes());
    out.extend_from_slice(&st.rings_mask.to_le_bytes());
    out.extend_from_slice(&st.secrets_mask.to_le_bytes());
}

/// Serializes `packet` into `out` with the specified header `protocol_version`.
pub fn encode_packet_with_version(
    packet: &NetPacket,
    protocol_version: u8,
    out: &mut Vec<u8>,
) -> Result<(), String> {
    out.clear();
    out.extend_from_slice(&PACKET_MAGIC);
    out.push(protocol_version);

    match packet {
        NetPacket::JoinRequest {
            nonce,
            game_version,
            content_compat_hash,
            platform_tag,
            appearance,
        } => {
            out.push(MSG_JOIN_REQUEST);
            out.extend_from_slice(&nonce.to_le_bytes());
            push_str(out, &sanitize_short_tag(game_version, "0.0.0", 24), MAX_VERSION_BYTES)?;
            out.extend_from_slice(&content_compat_hash.to_le_bytes());
            push_str(out, &sanitize_short_tag(platform_tag, "Unknown", 16), MAX_PLATFORM_BYTES)?;
            push_appearance(out, appearance)?;
        }
        NetPacket::JoinAccept {
            nonce,
            assigned_id,
            host_name,
            host_game_version,
            host_platform,
            content_compat_hash,
            world_secs,
            roster,
        } => {
            out.push(MSG_JOIN_ACCEPT);
            out.extend_from_slice(&nonce.to_le_bytes());
            out.extend_from_slice(&assigned_id.to_le_bytes());
            push_str(out, &sanitize_player_name(host_name), MAX_NAME_BYTES)?;
            push_str(out, &sanitize_short_tag(host_game_version, "0.0.0", 24), MAX_VERSION_BYTES)?;
            push_str(out, &sanitize_short_tag(host_platform, "Unknown", 16), MAX_PLATFORM_BYTES)?;
            out.extend_from_slice(&content_compat_hash.to_le_bytes());
            push_f64(out, *world_secs);
            let count = roster.len().min(MAX_PLAYERS);
            out.push(count as u8);
            for entry in roster.iter().take(count) {
                out.extend_from_slice(&entry.id.to_le_bytes());
                push_str(
                    out,
                    &sanitize_short_tag(&entry.platform_tag, "Unknown", 16),
                    MAX_PLATFORM_BYTES,
                )?;
                push_appearance(out, &entry.appearance)?;
                out.push(entry.landmark_id);
            }
        }
        NetPacket::JoinReject { nonce, reason } => {
            out.push(MSG_JOIN_REJECT);
            out.extend_from_slice(&nonce.to_le_bytes());
            push_str(out, &sanitize_short_text(reason, MAX_REASON_BYTES), MAX_REASON_BYTES)?;
        }
        NetPacket::Leave { sender_id, reason } => {
            out.push(MSG_LEAVE);
            out.extend_from_slice(&sender_id.to_le_bytes());
            push_str(out, &sanitize_short_text(reason, MAX_REASON_BYTES), MAX_REASON_BYTES)?;
        }
        NetPacket::Kick { reason } => {
            out.push(MSG_KICK);
            push_str(out, &sanitize_short_text(reason, MAX_REASON_BYTES), MAX_REASON_BYTES)?;
        }
        NetPacket::PeerJoined {
            id,
            platform_tag,
            appearance,
            landmark_id,
        } => {
            out.push(MSG_PEER_JOINED);
            out.extend_from_slice(&id.to_le_bytes());
            push_str(out, &sanitize_short_tag(platform_tag, "Unknown", 16), MAX_PLATFORM_BYTES)?;
            push_appearance(out, appearance)?;
            out.push(*landmark_id);
        }
        NetPacket::PeerLeft { id, reason } => {
            out.push(MSG_PEER_LEFT);
            out.extend_from_slice(&id.to_le_bytes());
            push_str(out, &sanitize_short_text(reason, MAX_REASON_BYTES), MAX_REASON_BYTES)?;
        }
        NetPacket::AppearanceUpdate {
            seq,
            id,
            appearance,
        } => {
            out.push(MSG_APPEARANCE_UPDATE);
            out.extend_from_slice(&seq.to_le_bytes());
            out.extend_from_slice(&id.to_le_bytes());
            push_appearance(out, appearance)?;
        }
        NetPacket::Snapshot {
            seq,
            sender_id,
            snap,
        } => {
            out.push(MSG_SNAPSHOT);
            out.extend_from_slice(&seq.to_le_bytes());
            out.extend_from_slice(&sender_id.to_le_bytes());
            push_snapshot(out, snap);
        }
        NetPacket::Event {
            seq,
            from_id,
            event,
        } => {
            out.push(MSG_EVENT);
            out.extend_from_slice(&seq.to_le_bytes());
            out.extend_from_slice(&from_id.to_le_bytes());
            push_event(out, event)?;
        }
        NetPacket::ReliableAck { seq } => {
            out.push(MSG_RELIABLE_ACK);
            out.extend_from_slice(&seq.to_le_bytes());
        }
        NetPacket::Ping {
            sender_id,
            nonce,
            sent_secs,
        } => {
            out.push(MSG_PING);
            out.extend_from_slice(&sender_id.to_le_bytes());
            out.extend_from_slice(&nonce.to_le_bytes());
            push_f64(out, *sent_secs);
        }
        NetPacket::Pong {
            sender_id,
            nonce,
            echoed_sent_secs,
        } => {
            out.push(MSG_PONG);
            out.extend_from_slice(&sender_id.to_le_bytes());
            out.extend_from_slice(&nonce.to_le_bytes());
            push_f64(out, *echoed_sent_secs);
        }
        NetPacket::WorldClockSync { world_secs } => {
            out.push(MSG_WORLD_CLOCK_SYNC);
            push_f64(out, *world_secs);
        }
        NetPacket::WorldStateSync { state } => {
            out.push(MSG_WORLD_STATE_SYNC);
            push_story_world_state(out, *state);
        }
        NetPacket::ElevatorStatesSync { states } => {
            if states.len() > MAX_ELEVATOR_SYNC_ENTRIES {
                return Err(format!(
                    "elevator sync count {} exceeds {MAX_ELEVATOR_SYNC_ENTRIES}",
                    states.len()
                ));
            }
            out.push(MSG_ELEVATOR_STATES_SYNC);
            out.push(states.len() as u8);
            for raw in states {
                let s = raw.sanitized();
                out.extend_from_slice(&s.building_idx.to_le_bytes());
                push_f32(out, s.cab_y_m);
                push_f32(out, s.door_open_frac);
                out.push(s.target_floor);
                out.push(s.phase);
            }
        }
        NetPacket::ElevatorCallRequest {
            building_idx,
            floor_idx,
        } => {
            out.push(MSG_ELEVATOR_CALL_REQUEST);
            out.extend_from_slice(&building_idx.to_le_bytes());
            out.push(*floor_idx);
        }
        NetPacket::LanBeacon {
            host_instance_id,
            host_name,
            game_version,
            content_compat_hash,
            host_platform,
            game_port,
            player_count,
            max_players,
        } => {
            out.push(MSG_LAN_BEACON);
            out.extend_from_slice(&host_instance_id.to_le_bytes());
            push_str(out, &sanitize_player_name(host_name), MAX_NAME_BYTES)?;
            push_str(out, &sanitize_short_tag(game_version, "0.0.0", 24), MAX_VERSION_BYTES)?;
            out.extend_from_slice(&content_compat_hash.to_le_bytes());
            push_str(out, &sanitize_short_tag(host_platform, "Unknown", 16), MAX_PLATFORM_BYTES)?;
            out.extend_from_slice(&game_port.to_le_bytes());
            out.push(*player_count);
            out.push(*max_players);
        }
    }

    if out.len() > MAX_PACKET_BYTES {
        let len = out.len();
        out.clear();
        return Err(format!("encoded packet exceeds {MAX_PACKET_BYTES} bytes ({len})"));
    }
    Ok(())
}

/// Serializes `packet` into `out` (cleared first) using [`PROTOCOL_VERSION`].
pub fn encode_packet(packet: &NetPacket, out: &mut Vec<u8>) -> Result<(), String> {
    encode_packet_with_version(packet, PROTOCOL_VERSION, out)
}

struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    fn remaining(&self) -> usize {
        self.buf.len().saturating_sub(self.pos)
    }

    fn take(&mut self, len: usize) -> Result<&'a [u8], String> {
        let end = self
            .pos
            .checked_add(len)
            .ok_or_else(|| "packet read overflow".to_string())?;
        let slice = self
            .buf
            .get(self.pos..end)
            .ok_or_else(|| format!("truncated packet: need {len} bytes, have {}", self.remaining()))?;
        self.pos = end;
        Ok(slice)
    }

    fn read_u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }

    fn read_u16(&mut self) -> Result<u16, String> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn read_u32(&mut self) -> Result<u32, String> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_f32(&mut self) -> Result<f32, String> {
        let b = self.take(4)?;
        let val = f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        if !val.is_finite() {
            return Err("non-finite f32 in packet".to_string());
        }
        Ok(val)
    }

    fn read_f64(&mut self) -> Result<f64, String> {
        let b = self.take(8)?;
        let val = f64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
        if !val.is_finite() {
            return Err("non-finite f64 in packet".to_string());
        }
        Ok(val)
    }

    fn read_vec3(&mut self) -> Result<[f32; 3], String> {
        Ok([self.read_f32()?, self.read_f32()?, self.read_f32()?])
    }

    fn read_str(&mut self, max_bytes: usize) -> Result<String, String> {
        let len = usize::from(self.read_u16()?);
        if len > max_bytes {
            return Err(format!("packet string exceeds {max_bytes} bytes ({len})"));
        }
        let raw = self.take(len)?;
        std::str::from_utf8(raw)
            .map(str::to_string)
            .map_err(|_| "invalid UTF-8 string in packet".to_string())
    }

    fn read_appearance(&mut self) -> Result<PlayerAppearance, String> {
        let name = sanitize_player_name(&self.read_str(MAX_NAME_BYTES)?);
        let color_idx = clamp_color_idx(self.read_u8()?);
        let mut equipped_gear = [u16::MAX; GEAR_SLOT_COUNT];
        for slot in &mut equipped_gear {
            *slot = self.read_u16()?;
        }
        Ok(PlayerAppearance {
            name,
            color_idx,
            equipped_gear,
        })
    }

    fn read_snapshot(&mut self) -> Result<FerretNetSnapshot, String> {
        let pos_m = self.read_vec3()?;
        let vel_mps = self.read_vec3()?;
        let yaw_rad = self.read_f32()?;
        let flags = FerretStateFlags(self.read_u16()?);
        let attack_timer_secs = self.read_f32()?.max(0.0);
        let dook_timer_secs = self.read_f32()?.max(0.0);
        let fur_wetness = self.read_f32()?.clamp(0.0, 1.0);
        let visual_scale = self.read_f32()?.clamp(REMOTE_SCALE_MIN, REMOTE_SCALE_MAX);
        let mut q = [
            self.read_f32()?,
            self.read_f32()?,
            self.read_f32()?,
            self.read_f32()?,
        ];
        let norm_sq = q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3];
        if norm_sq > 1e-8 {
            let inv = 1.0 / norm_sq.sqrt();
            q = [q[0] * inv, q[1] * inv, q[2] * inv, q[3] * inv];
        } else {
            q = [0.0, 0.0, 0.0, 1.0];
        }
        let landmark_id = self.read_u8()?;
        Ok(FerretNetSnapshot {
            pos_m,
            vel_mps,
            yaw_rad,
            flags,
            attack_timer_secs,
            dook_timer_secs,
            fur_wetness,
            visual_scale,
            ragdoll_rot_quat: q,
            landmark_id,
        })
    }

    fn read_event(&mut self) -> Result<GameplayNetEvent, String> {
        let tag = self.read_u8()?;
        let raw = match tag {
            EVT_DOOK => GameplayNetEvent::Dook {
                pos_m: self.read_vec3()?,
            },
            EVT_CHAOS_SCORED => GameplayNetEvent::ChaosScored {
                points: self.read_u32()?,
                label: self.read_str(MAX_LABEL_BYTES)?,
            },
            EVT_WORLD_RADIAL_IMPULSE => GameplayNetEvent::WorldRadialImpulse {
                center_m: self.read_vec3()?,
                radius_m: self.read_f32()?,
                power_mps: self.read_f32()?,
            },
            EVT_PLAYER_TACKLE => GameplayNetEvent::PlayerTackle {
                target_id: self.read_u16()?,
                impulse_vel_mps: self.read_vec3()?,
            },
            EVT_ABILITY_TRIGGERED => GameplayNetEvent::AbilityTriggered {
                gear_idx: self.read_u16()?,
                pos_m: self.read_vec3()?,
                yaw_rad: self.read_f32()?,
            },
            other => return Err(format!("unknown gameplay event tag {other}")),
        };
        sanitize_event_payload(&raw)
            .ok_or_else(|| "gameplay event failed bounds validation".to_string())
    }

    fn read_story_world_state(&mut self) -> Result<StoryWorldNetSnapshot, String> {
        let phase = self.read_u8()?;
        let mut biome_moods = [0_u8; STORY_MOOD_COUNT];
        for mood in &mut biome_moods {
            *mood = self.read_u8()?;
        }
        let hoard_den_stage = self.read_u8()?;
        let episode_barrier_mask = self.read_u8()?;
        let climax_flags = self.read_u8()?;
        let shinies_collected_mask = self.read_u8()?;
        let shinies_deposited_mask = self.read_u8()?;
        let trophies_mask = self.read_u32()?;
        let rings_mask = self.read_u32()?;
        let secrets_mask = self.read_u16()?;
        Ok(StoryWorldNetSnapshot {
            phase,
            biome_moods,
            hoard_den_stage,
            episode_barrier_mask,
            climax_flags,
            shinies_collected_mask,
            shinies_deposited_mask,
            trophies_mask,
            rings_mask,
            secrets_mask,
        }
        .sanitized())
    }
}

/// Inspects a raw datagram for a `JoinRequest` whose protocol version byte differs from
/// `expected_version`, returning `Some((client_protocol_version, nonce))`.
pub fn sniff_join_request_version_mismatch(bytes: &[u8], expected_version: u8) -> Option<(u8, u32)> {
    if bytes.len() < HEADER_BYTES || bytes.len() > MAX_PACKET_BYTES {
        return None;
    }
    if bytes[0..4] != PACKET_MAGIC || bytes[5] != MSG_JOIN_REQUEST {
        return None;
    }
    let client_version = bytes[4];
    if client_version == expected_version {
        return None;
    }
    let nonce = if bytes.len() >= HEADER_BYTES + 4 {
        u32::from_le_bytes([bytes[6], bytes[7], bytes[8], bytes[9]])
    } else {
        0
    };
    Some((client_version, nonce))
}

/// Decodes a `JoinReject` packet regardless of header protocol version so clients always
/// receive actionable mismatch errors from newer/older hosts.
pub fn decode_join_reject_any_version(bytes: &[u8]) -> Option<(u32, String)> {
    if bytes.len() < HEADER_BYTES || bytes.len() > MAX_PACKET_BYTES {
        return None;
    }
    if bytes[0..4] != PACKET_MAGIC || bytes[5] != MSG_JOIN_REJECT {
        return None;
    }
    let mut r = Reader::new(&bytes[HEADER_BYTES..]);
    let nonce = r.read_u32().ok()?;
    let reason = r.read_str(MAX_REASON_BYTES).ok()?;
    if r.remaining() != 0 {
        return None;
    }
    Some((nonce, reason))
}

/// Decodes a `LanBeacon` regardless of header protocol version so the lobby can flag
/// mismatched hosts cleanly instead of hiding them silently.
pub fn decode_lan_beacon_any_version(bytes: &[u8]) -> Option<(u8, NetPacket)> {
    if bytes.len() < HEADER_BYTES || bytes.len() > MAX_PACKET_BYTES {
        return None;
    }
    if bytes[0..4] != PACKET_MAGIC || bytes[5] != MSG_LAN_BEACON {
        return None;
    }
    let proto_version = bytes[4];
    let mut r = Reader::new(&bytes[HEADER_BYTES..]);
    let host_instance_id = r.read_u32().ok()?;
    let host_name = sanitize_player_name(&r.read_str(MAX_NAME_BYTES).ok()?);
    let game_version = sanitize_short_tag(&r.read_str(MAX_VERSION_BYTES).ok()?, "0.0.0", 24);
    let content_compat_hash = r.read_u32().ok()?;
    let host_platform = sanitize_short_tag(&r.read_str(MAX_PLATFORM_BYTES).ok()?, "Unknown", 16);
    let game_port = r.read_u16().ok()?;
    let player_count = r.read_u8().ok()?;
    let max_players = r.read_u8().ok()?;
    if r.remaining() != 0 {
        return None;
    }
    Some((
        proto_version,
        NetPacket::LanBeacon {
            host_instance_id,
            host_name,
            game_version,
            content_compat_hash,
            host_platform,
            game_port,
            player_count,
            max_players,
        },
    ))
}

/// Decodes and validates a raw UDP datagram into a [`NetPacket`].
pub fn decode_packet(bytes: &[u8]) -> Result<NetPacket, String> {
    decode_packet_with_version(bytes, PROTOCOL_VERSION)
}

/// Decodes and validates a raw UDP datagram requiring header `expected_version`.
pub fn decode_packet_with_version(bytes: &[u8], expected_version: u8) -> Result<NetPacket, String> {
    if bytes.len() < HEADER_BYTES {
        return Err(format!("packet too short ({} bytes)", bytes.len()));
    }
    if bytes.len() > MAX_PACKET_BYTES {
        return Err(format!("packet too large ({} bytes)", bytes.len()));
    }

    let mut r = Reader::new(bytes);
    let magic = r.take(4)?;
    if magic != PACKET_MAGIC {
        return Err("invalid packet magic header".to_string());
    }
    let version = r.read_u8()?;
    if version != expected_version {
        return Err(format!(
            "unsupported protocol version {version} (expected {expected_version})"
        ));
    }
    let msg_type = r.read_u8()?;

    let pkt = match msg_type {
        MSG_JOIN_REQUEST => NetPacket::JoinRequest {
            nonce: r.read_u32()?,
            game_version: sanitize_short_tag(&r.read_str(MAX_VERSION_BYTES)?, "0.0.0", 24),
            content_compat_hash: r.read_u32()?,
            platform_tag: sanitize_short_tag(&r.read_str(MAX_PLATFORM_BYTES)?, "Unknown", 16),
            appearance: r.read_appearance()?,
        },
        MSG_JOIN_ACCEPT => {
            let nonce = r.read_u32()?;
            let assigned_id = r.read_u16()?;
            let host_name = sanitize_player_name(&r.read_str(MAX_NAME_BYTES)?);
            let host_game_version = sanitize_short_tag(&r.read_str(MAX_VERSION_BYTES)?, "0.0.0", 24);
            let host_platform = sanitize_short_tag(&r.read_str(MAX_PLATFORM_BYTES)?, "Unknown", 16);
            let content_compat_hash = r.read_u32()?;
            let world_secs = r.read_f64()?;
            let count = usize::from(r.read_u8()?);
            if count > MAX_PLAYERS {
                return Err(format!("roster count {count} exceeds MAX_PLAYERS"));
            }
            let mut roster = Vec::with_capacity(count);
            for _ in 0..count {
                let id = r.read_u16()?;
                let platform_tag =
                    sanitize_short_tag(&r.read_str(MAX_PLATFORM_BYTES)?, "Unknown", 16);
                let appearance = r.read_appearance()?;
                let landmark_id = r.read_u8()?;
                roster.push(JoinRosterEntry {
                    id,
                    platform_tag,
                    appearance,
                    landmark_id,
                });
            }
            NetPacket::JoinAccept {
                nonce,
                assigned_id,
                host_name,
                host_game_version,
                host_platform,
                content_compat_hash,
                world_secs,
                roster,
            }
        }
        MSG_JOIN_REJECT => NetPacket::JoinReject {
            nonce: r.read_u32()?,
            reason: sanitize_short_text(&r.read_str(MAX_REASON_BYTES)?, MAX_REASON_BYTES),
        },
        MSG_LEAVE => NetPacket::Leave {
            sender_id: r.read_u16()?,
            reason: sanitize_short_text(&r.read_str(MAX_REASON_BYTES)?, MAX_REASON_BYTES),
        },
        MSG_KICK => NetPacket::Kick {
            reason: sanitize_short_text(&r.read_str(MAX_REASON_BYTES)?, MAX_REASON_BYTES),
        },
        MSG_PEER_JOINED => NetPacket::PeerJoined {
            id: r.read_u16()?,
            platform_tag: sanitize_short_tag(&r.read_str(MAX_PLATFORM_BYTES)?, "Unknown", 16),
            appearance: r.read_appearance()?,
            landmark_id: r.read_u8()?,
        },
        MSG_PEER_LEFT => NetPacket::PeerLeft {
            id: r.read_u16()?,
            reason: sanitize_short_text(&r.read_str(MAX_REASON_BYTES)?, MAX_REASON_BYTES),
        },
        MSG_APPEARANCE_UPDATE => NetPacket::AppearanceUpdate {
            seq: r.read_u32()?,
            id: r.read_u16()?,
            appearance: r.read_appearance()?,
        },
        MSG_SNAPSHOT => NetPacket::Snapshot {
            seq: r.read_u32()?,
            sender_id: r.read_u16()?,
            snap: r.read_snapshot()?,
        },
        MSG_EVENT => NetPacket::Event {
            seq: r.read_u32()?,
            from_id: r.read_u16()?,
            event: r.read_event()?,
        },
        MSG_RELIABLE_ACK => NetPacket::ReliableAck { seq: r.read_u32()? },
        MSG_PING => NetPacket::Ping {
            sender_id: r.read_u16()?,
            nonce: r.read_u32()?,
            sent_secs: r.read_f64()?,
        },
        MSG_PONG => NetPacket::Pong {
            sender_id: r.read_u16()?,
            nonce: r.read_u32()?,
            echoed_sent_secs: r.read_f64()?,
        },
        MSG_WORLD_CLOCK_SYNC => NetPacket::WorldClockSync {
            world_secs: r.read_f64()?,
        },
        MSG_WORLD_STATE_SYNC => NetPacket::WorldStateSync {
            state: r.read_story_world_state()?,
        },
        MSG_ELEVATOR_STATES_SYNC => {
            let count = usize::from(r.read_u8()?);
            if count > MAX_ELEVATOR_SYNC_ENTRIES {
                return Err(format!(
                    "elevator sync count {count} exceeds {MAX_ELEVATOR_SYNC_ENTRIES}"
                ));
            }
            let mut states = Vec::with_capacity(count);
            for _ in 0..count {
                let building_idx = r.read_u16()?;
                let cab_y_m = r.read_f32()?;
                let door_open_frac = r.read_f32()?;
                let target_floor = r.read_u8()?;
                let phase = r.read_u8()?;
                states.push(
                    ElevatorNetState {
                        building_idx,
                        cab_y_m,
                        door_open_frac,
                        target_floor,
                        phase,
                    }
                    .sanitized(),
                );
            }
            NetPacket::ElevatorStatesSync { states }
        }
        MSG_ELEVATOR_CALL_REQUEST => NetPacket::ElevatorCallRequest {
            building_idx: r.read_u16()?,
            floor_idx: r.read_u8()?,
        },
        MSG_LAN_BEACON => NetPacket::LanBeacon {
            host_instance_id: r.read_u32()?,
            host_name: sanitize_player_name(&r.read_str(MAX_NAME_BYTES)?),
            game_version: sanitize_short_tag(&r.read_str(MAX_VERSION_BYTES)?, "0.0.0", 24),
            content_compat_hash: r.read_u32()?,
            host_platform: sanitize_short_tag(&r.read_str(MAX_PLATFORM_BYTES)?, "Unknown", 16),
            game_port: r.read_u16()?,
            player_count: r.read_u8()?,
            max_players: r.read_u8()?,
        },
        other => return Err(format!("unknown packet type {other}")),
    };

    if r.remaining() != 0 {
        return Err(format!("unexpected trailing {} bytes in packet", r.remaining()));
    }
    Ok(pkt)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_appearance() -> PlayerAppearance {
        PlayerAppearance {
            name: "Noodle".to_string(),
            color_idx: 3,
            equipped_gear: [1, 4, u16::MAX, 12, u16::MAX],
        }
    }

    #[test]
    fn all_packet_variants_round_trip() {
        let packets = vec![
            NetPacket::JoinRequest {
                nonce: 0xDEAD_BEEF,
                game_version: "0.1.0".to_string(),
                content_compat_hash: 0xCAFE_BABE,
                platform_tag: "Linux".to_string(),
                appearance: sample_appearance(),
            },
            NetPacket::JoinAccept {
                nonce: 42,
                assigned_id: 2,
                host_name: "HostFerret".to_string(),
                host_game_version: "0.1.0".to_string(),
                host_platform: "Windows".to_string(),
                content_compat_hash: 0xCAFE_BABE,
                world_secs: 123.456,
                roster: vec![JoinRosterEntry {
                    id: 1,
                    platform_tag: "Windows".to_string(),
                    appearance: sample_appearance(),
                    landmark_id: 7,
                }],
            },
            NetPacket::JoinReject {
                nonce: 7,
                reason: "Session full".to_string(),
            },
            NetPacket::Leave {
                sender_id: 3,
                reason: "Bye".to_string(),
            },
            NetPacket::Kick {
                reason: "Bonked".to_string(),
            },
            NetPacket::PeerJoined {
                id: 4,
                platform_tag: "macOS".to_string(),
                appearance: sample_appearance(),
                landmark_id: 2,
            },
            NetPacket::PeerLeft {
                id: 4,
                reason: "Timeout".to_string(),
            },
            NetPacket::AppearanceUpdate {
                seq: 9,
                id: 2,
                appearance: sample_appearance(),
            },
            NetPacket::Snapshot {
                seq: 55,
                sender_id: 2,
                snap: FerretNetSnapshot {
                    pos_m: [10.0, 2.5, -3.0],
                    vel_mps: [1.0, 0.0, 4.0],
                    yaw_rad: 1.25,
                    flags: FerretStateFlags(FerretStateFlags::ON_FLOOR | FerretStateFlags::JETPACK),
                    attack_timer_secs: 0.25,
                    dook_timer_secs: 0.5,
                    fur_wetness: 0.75,
                    visual_scale: 1.1,
                    ragdoll_rot_quat: [0.0, 0.0, 0.0, 1.0],
                    landmark_id: 5,
                },
            },
            NetPacket::Event {
                seq: 11,
                from_id: 2,
                event: GameplayNetEvent::ChaosScored {
                    points: 450,
                    label: "Vase Bonanza".to_string(),
                },
            },
            NetPacket::Event {
                seq: 12,
                from_id: 1,
                event: GameplayNetEvent::Dook {
                    pos_m: [1.0, 2.0, 3.0],
                },
            },
            NetPacket::Event {
                seq: 13,
                from_id: 3,
                event: GameplayNetEvent::WorldRadialImpulse {
                    center_m: [4.0, 5.0, 6.0],
                    radius_m: 8.5,
                    power_mps: 14.0,
                },
            },
            NetPacket::Event {
                seq: 14,
                from_id: 2,
                event: GameplayNetEvent::PlayerTackle {
                    target_id: 3,
                    impulse_vel_mps: [5.0, 3.0, -2.0],
                },
            },
            NetPacket::Event {
                seq: 15,
                from_id: 4,
                event: GameplayNetEvent::AbilityTriggered {
                    gear_idx: 22,
                    pos_m: [0.0, 1.0, 2.0],
                    yaw_rad: -0.5,
                },
            },
            NetPacket::ReliableAck { seq: 15 },
            NetPacket::Ping {
                sender_id: 2,
                nonce: 99,
                sent_secs: 50.25,
            },
            NetPacket::Pong {
                sender_id: 1,
                nonce: 99,
                echoed_sent_secs: 50.25,
            },
            NetPacket::WorldClockSync { world_secs: 88.5 },
            NetPacket::WorldStateSync {
                state: StoryWorldNetSnapshot {
                    phase: 1,
                    biome_moods: [0, 1, 2, 0],
                    hoard_den_stage: 3,
                    episode_barrier_mask: 0b0101,
                    climax_flags: 0b110011,
                    shinies_collected_mask: 0b0111,
                    shinies_deposited_mask: 0b0011,
                    trophies_mask: 0x0003_FFFF,
                    rings_mask: 0x00AA_55FF,
                    secrets_mask: 0x05A5,
                },
            },
            NetPacket::ElevatorStatesSync {
                states: vec![
                    ElevatorNetState {
                        building_idx: 2,
                        cab_y_m: 14.5,
                        door_open_frac: 0.75,
                        target_floor: 3,
                        phase: 4,
                    },
                    ElevatorNetState {
                        building_idx: 9,
                        cab_y_m: 0.0,
                        door_open_frac: 1.0,
                        target_floor: 0,
                        phase: 2,
                    },
                ],
            },
            NetPacket::ElevatorCallRequest {
                building_idx: 4,
                floor_idx: 2,
            },
            NetPacket::LanBeacon {
                host_instance_id: 0x1234_5678,
                host_name: "IslandHost".to_string(),
                game_version: "0.1.0".to_string(),
                content_compat_hash: 0xCAFE_BABE,
                host_platform: "Android".to_string(),
                game_port: 7777,
                player_count: 3,
                max_players: 8,
            },
        ];

        let mut buf = Vec::with_capacity(MAX_PACKET_BYTES);
        for pkt in packets {
            encode_packet(&pkt, &mut buf).expect("encode");
            let decoded = decode_packet(&buf).expect("decode");
            assert_eq!(decoded, pkt);
        }
    }

    #[test]
    fn decoder_rejects_bad_magic_version_truncation_and_oversize() {
        let pkt = NetPacket::WorldClockSync { world_secs: 4.0 };
        let mut buf = Vec::new();
        encode_packet(&pkt, &mut buf).expect("encode");

        for len in 0..buf.len() {
            assert!(decode_packet(&buf[..len]).is_err(), "expected err at len {len}");
        }

        let mut bad_magic = buf.clone();
        bad_magic[0] = b'X';
        assert!(decode_packet(&bad_magic).is_err());

        let mut bad_ver = buf.clone();
        bad_ver[4] = PROTOCOL_VERSION + 1;
        assert!(decode_packet(&bad_ver).is_err());

        let mut trailing = buf.clone();
        trailing.push(0xAA);
        assert!(decode_packet(&trailing).is_err());

        let oversized = vec![0_u8; MAX_PACKET_BYTES + 1];
        assert!(decode_packet(&oversized).is_err());
    }

    #[test]
    fn cross_version_sniff_and_reject_decode_work() {
        let req = NetPacket::JoinRequest {
            nonce: 0x55AA_1122,
            game_version: "0.9.0".to_string(),
            content_compat_hash: 99,
            platform_tag: "Windows".to_string(),
            appearance: sample_appearance(),
        };
        let mut buf = Vec::new();
        encode_packet_with_version(&req, 99, &mut buf).expect("encode v99");
        assert_eq!(
            sniff_join_request_version_mismatch(&buf, PROTOCOL_VERSION),
            Some((99, 0x55AA_1122))
        );
        assert_eq!(sniff_join_request_version_mismatch(&buf, 99), None);

        let reject = NetPacket::JoinReject {
            nonce: 0x55AA_1122,
            reason: "Version mismatch".to_string(),
        };
        encode_packet_with_version(&reject, 7, &mut buf).expect("encode reject v7");
        assert_eq!(
            decode_join_reject_any_version(&buf),
            Some((0x55AA_1122, "Version mismatch".to_string()))
        );
    }

    #[test]
    fn decoder_rejects_nan_snapshot_values() {
        let mut buf = Vec::new();
        buf.extend_from_slice(&PACKET_MAGIC);
        buf.push(PROTOCOL_VERSION);
        buf.push(MSG_SNAPSHOT);
        buf.extend_from_slice(&1_u32.to_le_bytes());
        buf.extend_from_slice(&2_u16.to_le_bytes());
        buf.extend_from_slice(&f32::NAN.to_le_bytes());
        buf.extend_from_slice(&[0_u8; 64]);
        assert!(decode_packet(&buf).is_err());
    }

    #[test]
    fn wire_event_caps_control_chars_and_oob_gear_are_enforced() {
        let mut buf = Vec::new();
        // Chaos points clamped to MAX_CHAOS_EVENT_POINTS and control chars stripped.
        let chaos = NetPacket::Event {
            seq: 1,
            from_id: 2,
            event: GameplayNetEvent::ChaosScored {
                points: u32::MAX,
                label: "Mega\n\tBonk!\r".to_string(),
            },
        };
        encode_packet(&chaos, &mut buf).expect("encode chaos");
        match decode_packet(&buf).expect("decode chaos") {
            NetPacket::Event {
                event: GameplayNetEvent::ChaosScored { points, label },
                ..
            } => {
                assert_eq!(points, MAX_CHAOS_EVENT_POINTS);
                assert_eq!(label, "MegaBonk!");
            }
            other => panic!("unexpected packet: {other:?}"),
        }

        // Tackle magnitude clamped to TACKLE_MAX_IMPULSE_MPS.
        let tackle = NetPacket::Event {
            seq: 2,
            from_id: 2,
            event: GameplayNetEvent::PlayerTackle {
                target_id: 3,
                impulse_vel_mps: [1000.0, 0.0, 0.0],
            },
        };
        encode_packet(&tackle, &mut buf).expect("encode tackle");
        match decode_packet(&buf).expect("decode tackle") {
            NetPacket::Event {
                event: GameplayNetEvent::PlayerTackle { impulse_vel_mps, .. },
                ..
            } => {
                let mag = (impulse_vel_mps[0].powi(2)
                    + impulse_vel_mps[1].powi(2)
                    + impulse_vel_mps[2].powi(2))
                .sqrt();
                assert!((mag - TACKLE_MAX_IMPULSE_MPS).abs() < 1e-3);
            }
            other => panic!("unexpected packet: {other:?}"),
        }

        // World radial impulse clamped.
        let blast = NetPacket::Event {
            seq: 3,
            from_id: 2,
            event: GameplayNetEvent::WorldRadialImpulse {
                center_m: [1.0, 2.0, 3.0],
                radius_m: 999.0,
                power_mps: 999.0,
            },
        };
        encode_packet(&blast, &mut buf).expect("encode blast");
        match decode_packet(&buf).expect("decode blast") {
            NetPacket::Event {
                event:
                    GameplayNetEvent::WorldRadialImpulse {
                        radius_m,
                        power_mps,
                        ..
                    },
                ..
            } => {
                assert_eq!(radius_m, MAX_RADIAL_IMPULSE_RADIUS_M);
                assert_eq!(power_mps, MAX_RADIAL_IMPULSE_POWER_MPS);
            }
            other => panic!("unexpected packet: {other:?}"),
        }

        // Out-of-range AbilityTriggered gear index rejected on decode.
        let mut oob = Vec::new();
        oob.extend_from_slice(&PACKET_MAGIC);
        oob.push(PROTOCOL_VERSION);
        oob.push(MSG_EVENT);
        oob.extend_from_slice(&4_u32.to_le_bytes());
        oob.extend_from_slice(&2_u16.to_le_bytes());
        oob.push(EVT_ABILITY_TRIGGERED);
        oob.extend_from_slice(&(GEAR_CATALOG.len() as u16).to_le_bytes());
        oob.extend_from_slice(&[0_u8; 16]);
        assert!(decode_packet(&oob).is_err());

        // Control chars stripped from JoinReject reason.
        let rej = NetPacket::JoinReject {
            nonce: 9,
            reason: "Bad\nReason\x07!".to_string(),
        };
        encode_packet(&rej, &mut buf).expect("encode rej");
        match decode_packet(&buf).expect("decode rej") {
            NetPacket::JoinReject { reason, .. } => assert_eq!(reason, "BadReason!"),
            other => panic!("unexpected packet: {other:?}"),
        }

        // Elevator sync count ceiling enforced.
        let too_many = NetPacket::ElevatorStatesSync {
            states: vec![ElevatorNetState::default(); MAX_ELEVATOR_SYNC_ENTRIES + 1],
        };
        assert!(encode_packet(&too_many, &mut buf).is_err());
    }
}
