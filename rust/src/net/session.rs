//! Pure-Rust UDP multiplayer session engine (host relay, client handshake with strict
//! version/content verification, reliable event ACK/resend/dedup, 20 Hz snapshot streaming,
//! smooth remote interpolation, cross-platform socket hardening, and LAN discovery).
//!
//! Pure Rust (Godot-free) and unit-tested directly over live `127.0.0.1:0` UDP sockets under
//! `cargo test`. Uses zero extra dependencies (`std::net::UdpSocket` only).

use crate::net::join_code::{
    detect_local_lan_ipv4, directed_subnet_broadcast, encode_join_code, parse_join_target,
};
use crate::net::protocol::{
    JoinRosterEntry, MAX_PACKET_BYTES, NetPacket, PROTOCOL_VERSION,
    decode_join_reject_any_version, decode_lan_beacon_any_version, decode_packet_with_version,
    encode_packet_with_version, sanitize_event_payload, sniff_join_request_version_mismatch,
};
use crate::net::{
    CONTENT_COMPAT_HASH, DEFAULT_MP_PORT, ElevatorNetState, FerretNetSnapshot, GAME_VERSION,
    GameplayNetEvent, HOST_PLAYER_ID, InterpolatedRemoteFerret, LAN_DISCOVERY_PORT,
    LOCAL_PLATFORM_TAG, LanSessionEntry, MAX_ELEVATOR_SYNC_ENTRIES, MAX_PLAYERS,
    MultiplayerRosterRow, MultiplayerUiSnapshot, NetSessionEvent, PeerSummary, PlayerAppearance,
    PlayerId, SessionRole, StoryWorldNetSnapshot, TACKLE_MAX_SYNC_DIST_M, UNKNOWN_LANDMARK_ID,
};
use std::collections::HashMap;
use std::io::ErrorKind;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6, UdpSocket};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const SNAPSHOT_INTERVAL_SECS: f64 = 1.0 / 20.0;
const PING_INTERVAL_SECS: f64 = 1.0;
const CLOCK_SYNC_INTERVAL_SECS: f64 = 1.0;
const LAN_BEACON_INTERVAL_SECS: f64 = 1.5;
const LAN_BEACON_STALE_SECS: f64 = 5.0;
const PEER_TIMEOUT_SECS: f64 = 8.0;
const CONNECT_TIMEOUT_SECS: f64 = 6.0;
const CONNECT_RETRY_INTERVAL_SECS: f64 = 0.5;
const RELIABLE_RESEND_INTERVAL_SECS: f64 = 0.2;
const RELIABLE_MAX_ATTEMPTS: u8 = 5;
const MAX_PACKETS_PER_POLL: usize = 256;
const MAX_DISCOVERY_PACKETS_PER_POLL: usize = 64;
const MAX_LAN_SESSIONS: usize = 16;
const MAX_PENDING_RELIABLE_PER_TARGET: usize = 64;
const WARP_SNAP_DIST_M: f32 = 18.0;
const INTERP_RATE_HZ: f32 = 14.0;
const INTERP_MAX_EXTRAPOLATE_SECS: f32 = 0.15;
const RECV_BUFFER_BYTES: usize = 2048;
const DEDUP_WINDOW_BITS: u32 = 128;
const PING_RING_CAP: usize = 4;

static NONCE_COUNTER: AtomicU32 = AtomicU32::new(1);

fn next_nonce() -> u32 {
    let seq = NONCE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    let mixed = nanos ^ seq.wrapping_mul(0x9E37_79B9);
    if mixed == 0 { 1 } else { mixed }
}

/// Wrap-safe sequence comparison: returns `true` when `candidate` is strictly newer than `prev`.
#[inline]
fn seq_is_newer(candidate: u32, prev: u32) -> bool {
    let diff = candidate.wrapping_sub(prev);
    diff != 0 && diff < (u32::MAX / 2)
}

#[inline]
fn dist_sq_3(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    dx * dx + dy * dy + dz * dz
}

#[inline]
fn lerp_f32(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn lerp_angle_rad(a: f32, b: f32, t: f32) -> f32 {
    let mut delta = b - a;
    let tau = std::f32::consts::TAU;
    delta = (delta + std::f32::consts::PI).rem_euclid(tau) - std::f32::consts::PI;
    a + delta * t
}

fn nlerp_quat(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    let dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    let sign = if dot < 0.0 { -1.0 } else { 1.0 };
    let mut q = [
        lerp_f32(a[0], b[0] * sign, t),
        lerp_f32(a[1], b[1] * sign, t),
        lerp_f32(a[2], b[2] * sign, t),
        lerp_f32(a[3], b[3] * sign, t),
    ];
    let norm_sq = q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3];
    if norm_sq > 1e-8 {
        let inv = 1.0 / norm_sq.sqrt();
        q = [q[0] * inv, q[1] * inv, q[2] * inv, q[3] * inv];
    } else {
        q = [0.0, 0.0, 0.0, 1.0];
    }
    q
}

struct BuildIdentity {
    game_version: String,
    protocol_version: u8,
    content_compat_hash: u32,
    platform_tag: String,
}

impl Default for BuildIdentity {
    fn default() -> Self {
        Self {
            game_version: GAME_VERSION.to_string(),
            protocol_version: PROTOCOL_VERSION,
            content_compat_hash: CONTENT_COMPAT_HASH,
            platform_tag: LOCAL_PLATFORM_TAG.to_string(),
        }
    }
}

/// Fixed-size zero-allocation sliding high-water bitmask for reliable sequence deduplication.
///
/// Tracks the highest seen sequence plus the preceding 127 sequence numbers. Packets older than
/// `highest - 127` are permanently rejected so delayed replays can never re-fire after bursts.
struct SeenSeqWindow {
    initialized: bool,
    highest: u32,
    window: u128,
}

impl SeenSeqWindow {
    const fn new() -> Self {
        Self {
            initialized: false,
            highest: 0,
            window: 0,
        }
    }

    fn record_if_new(&mut self, seq: u32) -> bool {
        if seq == 0 {
            return false;
        }
        if !self.initialized {
            self.initialized = true;
            self.highest = seq;
            self.window = 1;
            return true;
        }
        if seq == self.highest {
            return false;
        }
        if seq_is_newer(seq, self.highest) {
            let diff = seq.wrapping_sub(self.highest);
            if diff >= DEDUP_WINDOW_BITS {
                self.window = 1;
            } else {
                self.window = (self.window << diff) | 1;
            }
            self.highest = seq;
            return true;
        }
        let age = self.highest.wrapping_sub(seq);
        if age >= DEDUP_WINDOW_BITS {
            return false;
        }
        let bit = 1_u128 << age;
        if (self.window & bit) != 0 {
            return false;
        }
        self.window |= bit;
        true
    }
}

struct PendingReliable {
    target_addr: SocketAddr,
    target_id: PlayerId,
    seq: u32,
    bytes: Vec<u8>,
    attempts: u8,
    last_sent_secs: f64,
}

struct RemotePeerState {
    id: PlayerId,
    addr: SocketAddr,
    join_nonce: u32,
    platform_tag: String,
    appearance: PlayerAppearance,
    landmark_id: u8,
    ping_ms: u16,
    last_heard_secs: Option<f64>,
    seen_reliable: SeenSeqWindow,
    target_snap: FerretNetSnapshot,
    has_snap: bool,
    last_snap_seq: u32,
    pose_initialized: bool,
    render_pos_m: [f32; 3],
    render_yaw_rad: f32,
    render_quat: [f32; 4],
    render_wetness: f32,
    render_scale: f32,
    time_since_snap_secs: f32,
}

impl RemotePeerState {
    fn new(
        id: PlayerId,
        addr: SocketAddr,
        join_nonce: u32,
        platform_tag: String,
        appearance: PlayerAppearance,
        landmark_id: u8,
        now_secs: Option<f64>,
    ) -> Self {
        let mut target_snap = FerretNetSnapshot::default();
        target_snap.landmark_id = landmark_id;
        Self {
            id,
            addr,
            join_nonce,
            platform_tag,
            appearance: appearance.sanitized(),
            landmark_id,
            ping_ms: 0,
            last_heard_secs: now_secs,
            seen_reliable: SeenSeqWindow::new(),
            target_snap,
            has_snap: false,
            last_snap_seq: 0,
            pose_initialized: false,
            render_pos_m: [0.0; 3],
            render_yaw_rad: 0.0,
            render_quat: [0.0, 0.0, 0.0, 1.0],
            render_wetness: 0.0,
            render_scale: 1.0,
            time_since_snap_secs: 0.0,
        }
    }

    fn summary(&self) -> PeerSummary {
        PeerSummary {
            id: self.id,
            name: self.appearance.name.clone(),
            platform_tag: self.platform_tag.clone(),
            color_idx: self.appearance.color_idx,
            is_host: self.id == HOST_PLAYER_ID,
            ping_ms: self.ping_ms,
            landmark_id: self.landmark_id,
        }
    }

    fn ingest_snapshot(&mut self, seq: u32, snap: FerretNetSnapshot) {
        if self.has_snap && !seq_is_newer(seq, self.last_snap_seq) {
            return;
        }
        self.has_snap = true;
        self.last_snap_seq = seq;
        self.target_snap = snap;
        self.landmark_id = snap.landmark_id;
        self.time_since_snap_secs = 0.0;
    }

    fn sample_pose(&mut self, render_dt: f32) -> InterpolatedRemoteFerret {
        let dt = render_dt.clamp(0.0, 0.1);
        let warp_sq = WARP_SNAP_DIST_M * WARP_SNAP_DIST_M;
        let snap = self.target_snap;
        if !self.pose_initialized || dist_sq_3(self.render_pos_m, snap.pos_m) > warp_sq {
            self.pose_initialized = true;
            self.render_pos_m = snap.pos_m;
            self.render_yaw_rad = snap.yaw_rad;
            self.render_quat = snap.ragdoll_rot_quat;
            self.render_wetness = snap.fur_wetness;
            self.render_scale = snap.visual_scale;
        } else {
            let extrap = self.time_since_snap_secs.min(INTERP_MAX_EXTRAPOLATE_SECS);
            let pred = [
                snap.pos_m[0] + snap.vel_mps[0] * extrap,
                snap.pos_m[1] + snap.vel_mps[1] * extrap,
                snap.pos_m[2] + snap.vel_mps[2] * extrap,
            ];
            let alpha = 1.0 - (-INTERP_RATE_HZ * dt).exp();
            self.render_pos_m = [
                lerp_f32(self.render_pos_m[0], pred[0], alpha),
                lerp_f32(self.render_pos_m[1], pred[1], alpha),
                lerp_f32(self.render_pos_m[2], pred[2], alpha),
            ];
            self.render_yaw_rad = lerp_angle_rad(self.render_yaw_rad, snap.yaw_rad, alpha);
            self.render_quat = nlerp_quat(self.render_quat, snap.ragdoll_rot_quat, alpha);
            self.render_wetness = lerp_f32(self.render_wetness, snap.fur_wetness, alpha);
            self.render_scale = lerp_f32(self.render_scale, snap.visual_scale, alpha);
        }
        self.time_since_snap_secs = (self.time_since_snap_secs + dt).min(1.0);

        InterpolatedRemoteFerret {
            player_id: self.id,
            appearance: self.appearance.clone(),
            pos_m: self.render_pos_m,
            vel_mps: snap.vel_mps,
            yaw_rad: self.render_yaw_rad,
            flags: snap.flags,
            attack_timer_secs: snap.attack_timer_secs,
            dook_timer_secs: snap.dook_timer_secs,
            fur_wetness: self.render_wetness,
            visual_scale: self.render_scale,
            ragdoll_rot_quat: self.render_quat,
            landmark_id: self.landmark_id,
        }
    }
}

struct DiscoveredLanHost {
    entry: LanSessionEntry,
    last_seen_secs: f64,
}

fn socket_for_addr<'a>(
    socket_v4: Option<&'a UdpSocket>,
    socket_v6: Option<&'a UdpSocket>,
    addr: SocketAddr,
) -> Option<&'a UdpSocket> {
    if addr.is_ipv6() {
        socket_v6.or(socket_v4)
    } else {
        socket_v4
    }
}

/// Authoritative UDP host/client multiplayer session controller.
pub struct MultiplayerSession {
    role: SessionRole,
    identity: BuildIdentity,
    socket: Option<UdpSocket>,
    socket_v6: Option<UdpSocket>,
    lan_tx_socket: Option<UdpSocket>,
    lan_rx_socket: Option<UdpSocket>,
    lan_discovery_port: u16,
    local_lan_ip: Ipv4Addr,
    local_id: PlayerId,
    local_appearance: PlayerAppearance,
    local_landmark_id: u8,
    local_snapshot: FerretNetSnapshot,
    host_name: String,
    host_instance_id: u32,
    server_addr: Option<SocketAddr>,
    bound_port: Option<u16>,
    lan_addr_str: String,
    join_code: String,
    max_players: u8,
    ping_ms: u16,
    status_text: String,
    last_error: String,
    connect_nonce: u32,
    connect_started_secs: Option<f64>,
    last_connect_tx_secs: f64,
    last_snapshot_tx_secs: f64,
    last_ping_tx_secs: f64,
    last_clock_sync_tx_secs: f64,
    last_beacon_tx_secs: f64,
    last_poll_secs: f64,
    next_peer_id: PlayerId,
    next_snapshot_seq: u32,
    next_reliable_seq: u32,
    next_ping_nonce: u32,
    pending_pings: [(u32, f64); PING_RING_CAP],
    pending_ping_cursor: usize,
    peers: HashMap<PlayerId, RemotePeerState>,
    addr_to_id: HashMap<SocketAddr, PlayerId>,
    pending_reliable: Vec<PendingReliable>,
    queued_events: Vec<NetSessionEvent>,
    lan_sessions: HashMap<u32, DiscoveredLanHost>,
    recv_buf: [u8; RECV_BUFFER_BYTES],
    send_buf: Vec<u8>,
}

impl Default for MultiplayerSession {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for MultiplayerSession {
    fn drop(&mut self) {
        self.disconnect();
        self.lan_rx_socket = None;
    }
}

impl MultiplayerSession {
    /// Creates an idle offline multiplayer session with zero bound sockets.
    pub fn new() -> Self {
        Self {
            role: SessionRole::Offline,
            identity: BuildIdentity::default(),
            socket: None,
            socket_v6: None,
            lan_tx_socket: None,
            lan_rx_socket: None,
            lan_discovery_port: LAN_DISCOVERY_PORT,
            local_lan_ip: Ipv4Addr::LOCALHOST,
            local_id: 0,
            local_appearance: PlayerAppearance::default(),
            local_landmark_id: UNKNOWN_LANDMARK_ID,
            local_snapshot: FerretNetSnapshot::default(),
            host_name: String::new(),
            host_instance_id: 0,
            server_addr: None,
            bound_port: None,
            lan_addr_str: String::new(),
            join_code: String::new(),
            max_players: MAX_PLAYERS as u8,
            ping_ms: 0,
            status_text: "Offline".to_string(),
            last_error: String::new(),
            connect_nonce: 0,
            connect_started_secs: None,
            last_connect_tx_secs: f64::NEG_INFINITY,
            last_snapshot_tx_secs: f64::NEG_INFINITY,
            last_ping_tx_secs: f64::NEG_INFINITY,
            last_clock_sync_tx_secs: f64::NEG_INFINITY,
            last_beacon_tx_secs: f64::NEG_INFINITY,
            last_poll_secs: 0.0,
            next_peer_id: HOST_PLAYER_ID + 1,
            next_snapshot_seq: 1,
            next_reliable_seq: 1,
            next_ping_nonce: 1,
            pending_pings: [(0, 0.0); PING_RING_CAP],
            pending_ping_cursor: 0,
            peers: HashMap::new(),
            addr_to_id: HashMap::new(),
            pending_reliable: Vec::new(),
            queued_events: Vec::new(),
            lan_sessions: HashMap::new(),
            recv_buf: [0; RECV_BUFFER_BYTES],
            send_buf: Vec::with_capacity(MAX_PACKET_BYTES),
        }
    }

    #[cfg(test)]
    pub(crate) fn set_lan_discovery_port(&mut self, port: u16) {
        self.lan_discovery_port = port;
        self.lan_rx_socket = None;
    }

    #[cfg(test)]
    pub(crate) fn set_build_identity_for_test(
        &mut self,
        game_version: &str,
        protocol_version: u8,
        content_compat_hash: u32,
        platform_tag: &str,
    ) {
        self.identity = BuildIdentity {
            game_version: game_version.to_string(),
            protocol_version,
            content_compat_hash,
            platform_tag: platform_tag.to_string(),
        };
    }

    /// Starts hosting a UDP session on `0.0.0.0:<port>`. Passing `0` binds an ephemeral port.
    ///
    /// Returns the actual bound UDP port.
    pub fn start_host(
        &mut self,
        port: u16,
        max_players: u8,
        appearance: PlayerAppearance,
    ) -> Result<u16, String> {
        let bind_addr = SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port);
        let socket = UdpSocket::bind(bind_addr)
            .map_err(|err| format!("failed to bind host UDP port {port}: {err}"))?;
        socket
            .set_nonblocking(true)
            .map_err(|err| format!("failed to set host socket non-blocking: {err}"))?;
        let actual_port = socket
            .local_addr()
            .map_err(|err| format!("failed to read bound host port: {err}"))?
            .port();
        // Best-effort IPv6 listener; cleanly ignored on IPv4-only hosts or when
        // IPV6_V6ONLY=0 makes binding [::]:<port> alongside 0.0.0.0:<port> return AddrInUse.
        let socket_v6 = UdpSocket::bind(SocketAddrV6::new(Ipv6Addr::UNSPECIFIED, actual_port, 0, 0))
            .ok()
            .and_then(|s| s.set_nonblocking(true).ok().map(|()| s));

        self.disconnect();

        let clean_app = appearance.sanitized();
        let lan_ip = detect_local_lan_ipv4();
        let lan_tx = UdpSocket::bind("0.0.0.0:0").ok().and_then(|s| {
            let _ = s.set_broadcast(true);
            let _ = s.set_nonblocking(true);
            Some(s)
        });

        self.role = SessionRole::Host;
        self.socket = Some(socket);
        self.socket_v6 = socket_v6;
        self.lan_tx_socket = lan_tx;
        self.local_lan_ip = lan_ip;
        self.local_id = HOST_PLAYER_ID;
        self.host_name = clean_app.name.clone();
        self.host_instance_id = next_nonce();
        self.local_appearance = clean_app;
        self.bound_port = Some(actual_port);
        self.lan_addr_str = format!("{lan_ip}:{actual_port}");
        self.join_code = encode_join_code(lan_ip, actual_port);
        self.max_players = max_players.clamp(2, MAX_PLAYERS as u8);
        self.ping_ms = 0;
        self.status_text = format!("Hosting on port {actual_port}");
        self.last_error.clear();
        self.reset_timers();
        self.next_peer_id = HOST_PLAYER_ID + 1;
        Ok(actual_port)
    }

    /// Starts joining a remote session specified as a join code, `IP:port`, or hostname.
    pub fn start_join(&mut self, target: &str, appearance: PlayerAppearance) -> Result<(), String> {
        let addr = parse_join_target(target)?;
        let bind_addr = if addr.is_ipv6() {
            "[::]:0"
        } else {
            "0.0.0.0:0"
        };
        let socket = UdpSocket::bind(bind_addr)
            .map_err(|err| format!("failed to bind client UDP socket: {err}"))?;
        socket
            .set_nonblocking(true)
            .map_err(|err| format!("failed to set client socket non-blocking: {err}"))?;
        let local_port = socket.local_addr().ok().map(|a| a.port());

        self.disconnect();

        let clean_app = appearance.sanitized();
        let nonce = next_nonce();
        let join_code = match addr {
            SocketAddr::V4(v4) => encode_join_code(*v4.ip(), v4.port()),
            SocketAddr::V6(_) => target.trim().to_string(),
        };

        self.role = SessionRole::Connecting;
        self.socket = Some(socket);
        self.server_addr = Some(addr);
        self.local_id = 0;
        self.local_appearance = clean_app;
        self.bound_port = local_port;
        self.lan_addr_str = addr.to_string();
        self.join_code = join_code;
        self.connect_nonce = nonce;
        self.connect_started_secs = None;
        self.status_text = format!("Connecting to {addr}...");
        self.last_error.clear();
        self.reset_timers();

        let pkt = self.build_join_request(nonce);
        self.send_packet_to(addr, &pkt);
        Ok(())
    }

    /// Cleanly disconnects from the active session (sending a best-effort `Leave` packet).
    pub fn disconnect(&mut self) {
        if self.role != SessionRole::Offline {
            let sender_id = self.local_id;
            let leave = NetPacket::Leave {
                sender_id,
                reason: "Left session".to_string(),
            };
            match self.role {
                SessionRole::Host => {
                    let addrs: Vec<SocketAddr> = self.peers.values().map(|p| p.addr).collect();
                    for addr in addrs {
                        self.send_packet_to(addr, &leave);
                    }
                }
                SessionRole::Client => {
                    if let Some(addr) = self.server_addr {
                        self.send_packet_to(addr, &leave);
                    }
                }
                SessionRole::Connecting | SessionRole::Offline => {}
            }
        }

        self.role = SessionRole::Offline;
        self.socket = None;
        self.socket_v6 = None;
        self.lan_tx_socket = None;
        self.server_addr = None;
        self.local_id = 0;
        self.host_name.clear();
        self.host_instance_id = 0;
        self.bound_port = None;
        self.lan_addr_str.clear();
        self.join_code.clear();
        self.ping_ms = 0;
        self.status_text = "Offline".to_string();
        self.connect_nonce = 0;
        self.connect_started_secs = None;
        self.peers.clear();
        self.addr_to_id.clear();
        self.pending_reliable.clear();
        self.queued_events.clear();
        self.reset_timers();
    }

    /// Returns `true` when hosting, connecting, or connected.
    pub fn is_active(&self) -> bool {
        self.role != SessionRole::Offline
    }

    /// Returns `true` only when fully connected as a client or actively hosting
    /// (excludes `SessionRole::Connecting` so Main Menu stays paused during handshake).
    pub fn is_connected_or_hosting(&self) -> bool {
        matches!(self.role, SessionRole::Host | SessionRole::Client)
    }

    /// Current session lifecycle role.
    pub fn role(&self) -> SessionRole {
        self.role
    }

    /// Assigned local player ID (`HOST_PLAYER_ID` for host, `0` when offline/connecting).
    pub fn local_id(&self) -> PlayerId {
        self.local_id
    }

    /// Bound local UDP port, if a session socket is open.
    pub fn bound_port(&self) -> Option<u16> {
        self.bound_port
    }

    /// Current shareable join code (`FRIZ-XXXX-XXXX-XXXX`), or empty when offline.
    pub fn join_code(&self) -> String {
        self.join_code.clone()
    }

    /// Total players in the session (including self when active, else `1`).
    pub fn peer_count(&self) -> usize {
        match self.role {
            SessionRole::Offline | SessionRole::Connecting => 1,
            SessionRole::Host | SessionRole::Client => 1 + self.peers.len(),
        }
    }

    /// Updates local appearance and broadcasts reliably to connected peers if changed.
    pub fn set_local_appearance(&mut self, appearance: PlayerAppearance) {
        let clean = appearance.sanitized();
        if clean == self.local_appearance {
            return;
        }
        self.local_appearance = clean.clone();
        if self.role == SessionRole::Host {
            self.host_name = clean.name.clone();
        }
        if self.role == SessionRole::Host || self.role == SessionRole::Client {
            let from_id = self.local_id;
            self.send_reliable_appearance(from_id, &clean, None);
        }
    }

    /// Updates the local player's current island landmark identifier.
    pub fn set_local_landmark(&mut self, landmark_id: u8) {
        self.local_landmark_id = landmark_id;
        self.local_snapshot.landmark_id = landmark_id;
    }

    /// Submits the latest local ferret kinematic/animation snapshot for 20 Hz transmission.
    pub fn submit_local_snapshot(&mut self, mut snap: FerretNetSnapshot) {
        if snap.landmark_id == UNKNOWN_LANDMARK_ID {
            snap.landmark_id = self.local_landmark_id;
        } else {
            self.local_landmark_id = snap.landmark_id;
        }
        self.local_snapshot = snap;
    }

    /// Queues a reliable gameplay event (ACK + up to 5 resend attempts) to peers.
    pub fn send_gameplay_event(&mut self, event: GameplayNetEvent) {
        if self.role != SessionRole::Host && self.role != SessionRole::Client {
            return;
        }
        let Some(safe_event) = sanitize_event_payload(&event) else {
            return;
        };
        let from_id = self.local_id;
        self.send_reliable_event(from_id, &safe_event, None);
    }

    /// Host-only: broadcasts the compact story/barrier/hoard/climax/collectible snapshot to all peers.
    pub fn broadcast_world_state(&mut self, state: StoryWorldNetSnapshot) {
        if self.role != SessionRole::Host {
            return;
        }
        let pkt = NetPacket::WorldStateSync {
            state: state.sanitized(),
        };
        self.broadcast_to_peers(&pkt, None);
    }

    /// Host-only: sends the compact story/barrier/hoard/climax/collectible snapshot to one peer.
    pub fn send_world_state_to(&mut self, peer_id: PlayerId, state: StoryWorldNetSnapshot) {
        if self.role != SessionRole::Host {
            return;
        }
        let Some(addr) = self.peers.get(&peer_id).map(|p| p.addr) else {
            return;
        };
        let pkt = NetPacket::WorldStateSync {
            state: state.sanitized(),
        };
        self.send_packet_to(addr, &pkt);
    }

    /// Host-only: broadcasts active elevator shaft states in MTU-safe chunks.
    pub fn broadcast_elevator_states(&mut self, states: &[ElevatorNetState]) {
        if self.role != SessionRole::Host || states.is_empty() || self.peers.is_empty() {
            return;
        }
        for chunk in states.chunks(MAX_ELEVATOR_SYNC_ENTRIES) {
            let pkt = NetPacket::ElevatorStatesSync {
                states: chunk.iter().copied().map(ElevatorNetState::sanitized).collect(),
            };
            self.broadcast_to_peers(&pkt, None);
        }
    }

    /// Client-only: forwards an elevator floor call/destination request to the host.
    pub fn send_elevator_call(&mut self, building_idx: u16, floor_idx: u8) {
        if self.role != SessionRole::Client {
            return;
        }
        let Some(server_addr) = self.server_addr else {
            return;
        };
        let pkt = NetPacket::ElevatorCallRequest {
            building_idx,
            floor_idx,
        };
        self.send_packet_to(server_addr, &pkt);
    }

    /// Host-only: forcibly removes a connected client peer and notifies remaining clients.
    pub fn kick_peer(&mut self, id: PlayerId) -> bool {
        if self.role != SessionRole::Host || id == HOST_PLAYER_ID {
            return false;
        }
        let Some(peer) = self.peers.remove(&id) else {
            return false;
        };
        self.addr_to_id.remove(&peer.addr);
        self.pending_reliable.retain(|p| p.target_id != id);

        let kick_pkt = NetPacket::Kick {
            reason: "Kicked by host".to_string(),
        };
        self.send_packet_to(peer.addr, &kick_pkt);

        let left_pkt = NetPacket::PeerLeft {
            id,
            reason: "Kicked by host".to_string(),
        };
        self.broadcast_to_peers(&left_pkt, None);
        self.queued_events.push(NetSessionEvent::PeerLeft {
            id,
            name: peer.appearance.name,
            reason: "Kicked by host".to_string(),
        });
        true
    }

    /// Opens the non-blocking LAN discovery listener on `0.0.0.0:LAN_DISCOVERY_PORT` (if not
    /// already open), tolerating `AddrInUse` gracefully so two local instances can coexist.
    pub fn refresh_lan_discovery(&mut self) {
        self.prune_stale_lan_sessions(self.last_poll_secs);
        if self.lan_rx_socket.is_some() {
            return;
        }
        let bind_addr = SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, self.lan_discovery_port);
        match UdpSocket::bind(bind_addr) {
            Ok(sock) => {
                if sock.set_nonblocking(true).is_ok() {
                    self.lan_rx_socket = Some(sock);
                }
            }
            Err(err) if err.kind() == ErrorKind::AddrInUse => {}
            Err(err) => {
                self.last_error = format!("LAN discovery bind failed: {err}");
            }
        }
    }

    /// Releases the LAN discovery listening socket and clears cached LAN lobby entries.
    pub fn stop_lan_discovery(&mut self) {
        self.lan_rx_socket = None;
        self.lan_sessions.clear();
    }

    /// Pumps incoming UDP traffic, reliable retries, keepalives, 20 Hz snapshots, and LAN beacons.
    pub fn poll(
        &mut self,
        dt_secs: f32,
        now_secs: f64,
        local_world_secs: f64,
        out_events: &mut Vec<NetSessionEvent>,
    ) {
        let _ = dt_secs;
        self.last_poll_secs = now_secs;

        if !self.queued_events.is_empty() {
            out_events.append(&mut self.queued_events);
        }

        self.poll_lan_discovery(now_secs);

        if self.role == SessionRole::Offline {
            return;
        }

        self.pump_game_socket(now_secs, local_world_secs, out_events);

        match self.role {
            SessionRole::Offline => {}
            SessionRole::Connecting => {
                self.tick_connecting(now_secs, out_events);
            }
            SessionRole::Host => {
                self.tick_host(now_secs, local_world_secs, out_events);
            }
            SessionRole::Client => {
                self.tick_client(now_secs, out_events);
            }
        }

        self.tick_reliable_resends(now_secs);
    }

    /// Samples a smoothly interpolated render pose for `id` (snaps on warps > 18 m).
    /// Returns `None` until at least one real snapshot has arrived from `id` so peers never
    /// spawn at world origin `(0, 0, 0)`.
    pub fn sample_remote_pose(
        &mut self,
        id: PlayerId,
        render_dt: f32,
    ) -> Option<InterpolatedRemoteFerret> {
        let peer = self.peers.get_mut(&id)?;
        if !peer.has_snap {
            return None;
        }
        Some(peer.sample_pose(render_dt))
    }

    /// Returns all currently known remote peer IDs sorted ascending.
    pub fn remote_peer_ids(&self) -> Vec<PlayerId> {
        let mut ids = Vec::with_capacity(self.peers.len());
        self.fill_remote_peer_ids(&mut ids);
        ids
    }

    /// Zero-alloc variant filling `out` with sorted remote peer IDs.
    pub fn fill_remote_peer_ids(&self, out: &mut Vec<PlayerId>) {
        out.clear();
        out.extend(self.peers.keys().copied());
        out.sort_unstable();
    }

    /// Returns the latest known world position `[x, y, z]` for remote peer `id`, or `None`
    /// if no snapshot has arrived yet.
    pub fn remote_peer_pos(&self, id: PlayerId) -> Option<[f32; 3]> {
        let peer = self.peers.get(&id)?;
        if !peer.has_snap {
            return None;
        }
        Some(peer.target_snap.pos_m)
    }

    /// Constructs a UI-facing snapshot of the current session, roster, and LAN lobby list.
    pub fn build_ui_snapshot(&self) -> MultiplayerUiSnapshot {
        let mut roster = Vec::new();
        if self.role == SessionRole::Host || self.role == SessionRole::Client {
            roster.push(MultiplayerRosterRow {
                id: self.local_id,
                name: self.local_appearance.name.clone(),
                platform_tag: self.identity.platform_tag.clone(),
                color_idx: self.local_appearance.color_idx,
                is_local: true,
                is_host: self.role == SessionRole::Host,
                ping_ms: if self.role == SessionRole::Client {
                    self.ping_ms
                } else {
                    0
                },
                landmark_id: self.local_landmark_id,
            });
            for peer in self.peers.values() {
                roster.push(MultiplayerRosterRow {
                    id: peer.id,
                    name: peer.appearance.name.clone(),
                    platform_tag: peer.platform_tag.clone(),
                    color_idx: peer.appearance.color_idx,
                    is_local: false,
                    is_host: peer.id == HOST_PLAYER_ID,
                    ping_ms: peer.ping_ms,
                    landmark_id: peer.landmark_id,
                });
            }
            roster.sort_by_key(|row| (!row.is_host, row.id));
        }

        let mut lan_sessions: Vec<LanSessionEntry> = self
            .lan_sessions
            .values()
            .map(|h| h.entry.clone())
            .collect();
        lan_sessions.sort_by(|a, b| a.host_name.cmp(&b.host_name).then(a.addr_str.cmp(&b.addr_str)));

        MultiplayerUiSnapshot {
            role: self.role,
            game_version: self.identity.game_version.clone(),
            protocol_version: self.identity.protocol_version,
            content_compat_hash: self.identity.content_compat_hash,
            local_platform: self.identity.platform_tag.clone(),
            local_id: self.local_id,
            local_name: self.local_appearance.name.clone(),
            local_color_idx: self.local_appearance.color_idx,
            host_name: self.host_name.clone(),
            bound_port: self.bound_port,
            lan_addr_str: self.lan_addr_str.clone(),
            join_code: self.join_code.clone(),
            max_players: self.max_players,
            ping_ms: self.ping_ms,
            status_text: self.status_text.clone(),
            last_error: self.last_error.clone(),
            roster,
            lan_sessions,
        }
    }

    fn build_join_request(&self, nonce: u32) -> NetPacket {
        NetPacket::JoinRequest {
            nonce,
            game_version: self.identity.game_version.clone(),
            content_compat_hash: self.identity.content_compat_hash,
            platform_tag: self.identity.platform_tag.clone(),
            appearance: self.local_appearance.clone(),
        }
    }

    fn reset_timers(&mut self) {
        self.last_connect_tx_secs = f64::NEG_INFINITY;
        self.last_snapshot_tx_secs = f64::NEG_INFINITY;
        self.last_ping_tx_secs = f64::NEG_INFINITY;
        self.last_clock_sync_tx_secs = f64::NEG_INFINITY;
        self.last_beacon_tx_secs = f64::NEG_INFINITY;
        self.pending_pings = [(0, 0.0); PING_RING_CAP];
        self.pending_ping_cursor = 0;
    }

    fn record_sent_ping(&mut self, nonce: u32, sent_secs: f64) {
        self.pending_pings[self.pending_ping_cursor] = (nonce, sent_secs);
        self.pending_ping_cursor = (self.pending_ping_cursor + 1) % PING_RING_CAP;
    }

    fn validate_pong(&self, nonce: u32, echoed_sent_secs: f64, now_secs: f64) -> Option<u16> {
        if nonce == 0 || !echoed_sent_secs.is_finite() || !now_secs.is_finite() {
            return None;
        }
        if echoed_sent_secs > now_secs {
            return None;
        }
        let matched = self
            .pending_pings
            .iter()
            .any(|&(n, s)| n == nonce && (s - echoed_sent_secs).abs() < 1e-4);
        if !matched {
            return None;
        }
        let rtt_ms = ((now_secs - echoed_sent_secs).max(0.0) * 1000.0).round() as u16;
        Some(rtt_ms)
    }

    fn send_packet_to(&mut self, addr: SocketAddr, pkt: &NetPacket) {
        if socket_for_addr(self.socket.as_ref(), self.socket_v6.as_ref(), addr).is_none() {
            return;
        }
        if encode_packet_with_version(pkt, self.identity.protocol_version, &mut self.send_buf).is_ok()
            && let Some(sock) = socket_for_addr(self.socket.as_ref(), self.socket_v6.as_ref(), addr)
        {
            let _ = sock.send_to(&self.send_buf, addr);
        }
    }

    fn broadcast_to_peers(&mut self, pkt: &NetPacket, exclude_id: Option<PlayerId>) {
        if self.socket.is_none() && self.socket_v6.is_none() {
            return;
        }
        if encode_packet_with_version(pkt, self.identity.protocol_version, &mut self.send_buf).is_err()
        {
            return;
        }
        for peer in self.peers.values() {
            if Some(peer.id) == exclude_id {
                continue;
            }
            if let Some(sock) =
                socket_for_addr(self.socket.as_ref(), self.socket_v6.as_ref(), peer.addr)
            {
                let _ = sock.send_to(&self.send_buf, peer.addr);
            }
        }
    }

    fn enqueue_reliable(
        &mut self,
        target_id: PlayerId,
        target_addr: SocketAddr,
        seq: u32,
        bytes: Vec<u8>,
    ) {
        if let Some(sock) = socket_for_addr(self.socket.as_ref(), self.socket_v6.as_ref(), target_addr)
        {
            let _ = sock.send_to(&bytes, target_addr);
        }
        let target_count = self
            .pending_reliable
            .iter()
            .filter(|p| p.target_id == target_id)
            .count();
        if target_count >= MAX_PENDING_RELIABLE_PER_TARGET
            && let Some(pos) = self
                .pending_reliable
                .iter()
                .position(|p| p.target_id == target_id)
        {
            self.pending_reliable.remove(pos);
        }
        self.pending_reliable.push(PendingReliable {
            target_addr,
            target_id,
            seq,
            bytes,
            attempts: 1,
            last_sent_secs: self.last_poll_secs,
        });
    }

    fn send_reliable_event(
        &mut self,
        from_id: PlayerId,
        event: &GameplayNetEvent,
        exclude_id: Option<PlayerId>,
    ) {
        let targets = self.target_links(exclude_id);
        for (target_id, addr) in targets {
            let seq = self.alloc_reliable_seq();
            let pkt = NetPacket::Event {
                seq,
                from_id,
                event: event.clone(),
            };
            let mut bytes = Vec::with_capacity(MAX_PACKET_BYTES);
            if encode_packet_with_version(&pkt, self.identity.protocol_version, &mut bytes).is_ok()
            {
                self.enqueue_reliable(target_id, addr, seq, bytes);
            }
        }
    }

    fn send_reliable_appearance(
        &mut self,
        origin_id: PlayerId,
        appearance: &PlayerAppearance,
        exclude_id: Option<PlayerId>,
    ) {
        let targets = self.target_links(exclude_id);
        for (target_id, addr) in targets {
            let seq = self.alloc_reliable_seq();
            let pkt = NetPacket::AppearanceUpdate {
                seq,
                id: origin_id,
                appearance: appearance.clone(),
            };
            let mut bytes = Vec::with_capacity(MAX_PACKET_BYTES);
            if encode_packet_with_version(&pkt, self.identity.protocol_version, &mut bytes).is_ok()
            {
                self.enqueue_reliable(target_id, addr, seq, bytes);
            }
        }
    }

    fn target_links(&self, exclude_id: Option<PlayerId>) -> Vec<(PlayerId, SocketAddr)> {
        match self.role {
            SessionRole::Host => self
                .peers
                .values()
                .filter(|p| Some(p.id) != exclude_id)
                .map(|p| (p.id, p.addr))
                .collect(),
            SessionRole::Client => match self.server_addr {
                Some(addr) if Some(HOST_PLAYER_ID) != exclude_id => vec![(HOST_PLAYER_ID, addr)],
                _ => Vec::new(),
            },
            SessionRole::Offline | SessionRole::Connecting => Vec::new(),
        }
    }

    fn alloc_reliable_seq(&mut self) -> u32 {
        let seq = self.next_reliable_seq;
        self.next_reliable_seq = self.next_reliable_seq.wrapping_add(1).max(1);
        seq
    }

    fn tick_reliable_resends(&mut self, now_secs: f64) {
        if self.pending_reliable.is_empty() {
            return;
        }
        if self.socket.is_none() && self.socket_v6.is_none() {
            self.pending_reliable.clear();
            return;
        }
        let mut idx = 0;
        while idx < self.pending_reliable.len() {
            let entry = &mut self.pending_reliable[idx];
            if now_secs - entry.last_sent_secs >= RELIABLE_RESEND_INTERVAL_SECS {
                if entry.attempts >= RELIABLE_MAX_ATTEMPTS {
                    self.pending_reliable.swap_remove(idx);
                    continue;
                }
                if let Some(sock) =
                    socket_for_addr(self.socket.as_ref(), self.socket_v6.as_ref(), entry.target_addr)
                {
                    let _ = sock.send_to(&entry.bytes, entry.target_addr);
                }
                entry.attempts += 1;
                entry.last_sent_secs = now_secs;
            }
            idx += 1;
        }
    }

    fn poll_lan_discovery(&mut self, now_secs: f64) {
        for _ in 0..MAX_DISCOVERY_PACKETS_PER_POLL {
            let recv = match self.lan_rx_socket {
                Some(ref sock) => sock.recv_from(&mut self.recv_buf),
                None => break,
            };
            let (len, from_addr) = match recv {
                Ok(pair) => pair,
                Err(err) if err.kind() == ErrorKind::WouldBlock => break,
                // Windows WSAECONNRESET (10054) and POSIX EINTR must not abort draining.
                Err(err)
                    if err.kind() == ErrorKind::ConnectionReset
                        || err.kind() == ErrorKind::Interrupted =>
                {
                    continue;
                }
                Err(_) => break,
            };
            let Some((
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
            )) = decode_lan_beacon_any_version(&self.recv_buf[..len])
            else {
                continue;
            };
            if game_port == 0 {
                continue;
            }
            let SocketAddr::V4(v4) = from_addr else {
                continue;
            };
            let ip = *v4.ip();
            let is_loopback = ip.is_loopback();
            let mut addr_str = format!("{ip}:{game_port}");
            let mut join_code = encode_join_code(ip, game_port);

            if is_loopback
                && let Some(existing) = self.lan_sessions.get(&host_instance_id)
                && !existing.entry.addr_str.starts_with("127.")
            {
                addr_str = existing.entry.addr_str.clone();
                join_code = existing.entry.join_code.clone();
            }

            if self.lan_sessions.len() >= MAX_LAN_SESSIONS
                && !self.lan_sessions.contains_key(&host_instance_id)
                && let Some(oldest_key) = self
                    .lan_sessions
                    .iter()
                    .min_by(|a, b| a.1.last_seen_secs.total_cmp(&b.1.last_seen_secs))
                    .map(|(&k, _)| k)
            {
                self.lan_sessions.remove(&oldest_key);
            }
            let is_compatible = proto_version == self.identity.protocol_version
                && game_version == self.identity.game_version
                && content_compat_hash == self.identity.content_compat_hash;
            let entry = LanSessionEntry {
                host_name,
                host_game_version: game_version,
                host_platform,
                protocol_version: proto_version,
                is_compatible,
                addr_str,
                join_code,
                player_count,
                max_players,
                last_seen_ms: (now_secs.max(0.0) * 1000.0) as u64,
            };
            self.lan_sessions.insert(
                host_instance_id,
                DiscoveredLanHost {
                    entry,
                    last_seen_secs: now_secs,
                },
            );
        }
        self.prune_stale_lan_sessions(now_secs);
    }

    fn prune_stale_lan_sessions(&mut self, now_secs: f64) {
        self.lan_sessions
            .retain(|_, host| now_secs - host.last_seen_secs <= LAN_BEACON_STALE_SECS);
    }

    fn pump_game_socket(
        &mut self,
        now_secs: f64,
        local_world_secs: f64,
        out_events: &mut Vec<NetSessionEvent>,
    ) {
        self.drain_socket(false, now_secs, local_world_secs, out_events);
        if self.role != SessionRole::Offline && self.socket_v6.is_some() {
            self.drain_socket(true, now_secs, local_world_secs, out_events);
        }
    }

    fn drain_socket(
        &mut self,
        use_v6: bool,
        now_secs: f64,
        local_world_secs: f64,
        out_events: &mut Vec<NetSessionEvent>,
    ) {
        for _ in 0..MAX_PACKETS_PER_POLL {
            let sock = if use_v6 {
                self.socket_v6.as_ref()
            } else {
                self.socket.as_ref()
            };
            let recv = match sock {
                Some(sock) => sock.recv_from(&mut self.recv_buf),
                None => break,
            };
            let (len, from_addr) = match recv {
                Ok(pair) => pair,
                Err(err) if err.kind() == ErrorKind::WouldBlock => break,
                // Guard against Windows WSAECONNRESET (10054) on UDP ICMP port-unreachable.
                Err(err)
                    if err.kind() == ErrorKind::ConnectionReset
                        || err.kind() == ErrorKind::Interrupted =>
                {
                    continue;
                }
                Err(_) => break,
            };

            if self.role == SessionRole::Host
                && let Some((client_proto, nonce)) =
                    sniff_join_request_version_mismatch(&self.recv_buf[..len], self.identity.protocol_version)
            {
                let reason = format!(
                    "Version mismatch: host uses protocol v{} (Frizzy Foe v{}), you use protocol v{client_proto}. Update both games to the same version!",
                    self.identity.protocol_version, self.identity.game_version
                );
                let reject = NetPacket::JoinReject { nonce, reason };
                self.send_packet_to(from_addr, &reject);
                continue;
            }

            let pkt = match decode_packet_with_version(
                &self.recv_buf[..len],
                self.identity.protocol_version,
            ) {
                Ok(p) => p,
                Err(_) => {
                    if self.role == SessionRole::Connecting
                        && self.server_addr == Some(from_addr)
                        && let Some((nonce, reason)) =
                            decode_join_reject_any_version(&self.recv_buf[..len])
                        && nonce == self.connect_nonce
                    {
                        self.last_error = reason.clone();
                        self.disconnect();
                        out_events.push(NetSessionEvent::ConnectionFailed { reason });
                        break;
                    }
                    continue;
                }
            };

            match self.role {
                SessionRole::Host => {
                    self.handle_host_packet(from_addr, pkt, now_secs, local_world_secs, out_events);
                }
                SessionRole::Connecting => {
                    self.handle_connecting_packet(from_addr, pkt, now_secs, out_events);
                }
                SessionRole::Client => {
                    self.handle_client_packet(from_addr, pkt, now_secs, out_events);
                }
                SessionRole::Offline => break,
            }
            if self.role == SessionRole::Offline {
                break;
            }
        }
    }

    fn handle_connecting_packet(
        &mut self,
        from_addr: SocketAddr,
        pkt: NetPacket,
        now_secs: f64,
        out_events: &mut Vec<NetSessionEvent>,
    ) {
        if self.server_addr != Some(from_addr) {
            return;
        }
        match pkt {
            NetPacket::JoinAccept {
                nonce,
                assigned_id,
                host_name,
                host_game_version,
                host_platform,
                content_compat_hash,
                world_secs,
                roster,
            } if nonce == self.connect_nonce
                && assigned_id != 0
                && assigned_id != HOST_PLAYER_ID => {
                if host_game_version != self.identity.game_version
                    || content_compat_hash != self.identity.content_compat_hash
                {
                    let reason = format!(
                        "Version mismatch: host uses Frizzy Foe v{host_game_version}, you use v{}. Update both games to the same version!",
                        self.identity.game_version
                    );
                    self.last_error = reason.clone();
                    self.disconnect();
                    out_events.push(NetSessionEvent::ConnectionFailed { reason });
                    return;
                }

                self.role = SessionRole::Client;
                self.local_id = assigned_id;
                self.host_name = host_name.clone();
                self.status_text = format!("Connected to {host_name}");
                self.last_error.clear();
                self.peers.clear();
                self.addr_to_id.clear();
                self.addr_to_id.insert(from_addr, HOST_PLAYER_ID);

                for entry in roster {
                    if entry.id == self.local_id || entry.id == 0 {
                        continue;
                    }
                    let peer = RemotePeerState::new(
                        entry.id,
                        from_addr,
                        0,
                        entry.platform_tag,
                        entry.appearance,
                        entry.landmark_id,
                        Some(now_secs),
                    );
                    self.peers.insert(entry.id, peer);
                }
                if !self.peers.contains_key(&HOST_PLAYER_ID) {
                    let fallback_host = PlayerAppearance {
                        name: host_name.clone(),
                        ..PlayerAppearance::default()
                    };
                    self.peers.insert(
                        HOST_PLAYER_ID,
                        RemotePeerState::new(
                            HOST_PLAYER_ID,
                            from_addr,
                            0,
                            host_platform,
                            fallback_host,
                            UNKNOWN_LANDMARK_ID,
                            Some(now_secs),
                        ),
                    );
                }

                out_events.push(NetSessionEvent::Connected {
                    local_id: assigned_id,
                    host_name,
                });
                out_events.push(NetSessionEvent::WorldClockSync { world_secs });
            }
            NetPacket::JoinReject { nonce, reason } if nonce == self.connect_nonce => {
                self.last_error = reason.clone();
                self.disconnect();
                out_events.push(NetSessionEvent::ConnectionFailed { reason });
            }
            _ => {}
        }
    }

    fn handle_host_packet(
        &mut self,
        from_addr: SocketAddr,
        pkt: NetPacket,
        now_secs: f64,
        local_world_secs: f64,
        out_events: &mut Vec<NetSessionEvent>,
    ) {
        if let NetPacket::JoinRequest {
            nonce,
            game_version,
            content_compat_hash,
            platform_tag,
            appearance,
        } = pkt
        {
            self.handle_join_request(
                from_addr,
                nonce,
                game_version,
                content_compat_hash,
                platform_tag,
                appearance,
                now_secs,
                local_world_secs,
                out_events,
            );
            return;
        }

        let Some(&peer_id) = self.addr_to_id.get(&from_addr) else {
            return;
        };
        if let Some(peer) = self.peers.get_mut(&peer_id) {
            peer.last_heard_secs = Some(now_secs);
        }

        match pkt {
            NetPacket::Leave { reason, .. } => {
                if let Some(peer) = self.peers.remove(&peer_id) {
                    self.addr_to_id.remove(&from_addr);
                    self.pending_reliable.retain(|p| p.target_id != peer_id);
                    let left = NetPacket::PeerLeft {
                        id: peer_id,
                        reason: reason.clone(),
                    };
                    self.broadcast_to_peers(&left, None);
                    out_events.push(NetSessionEvent::PeerLeft {
                        id: peer_id,
                        name: peer.appearance.name,
                        reason,
                    });
                }
            }
            NetPacket::Snapshot { seq, snap, .. } => {
                if let Some(peer) = self.peers.get_mut(&peer_id) {
                    peer.ingest_snapshot(seq, snap);
                }
                let relay = NetPacket::Snapshot {
                    seq,
                    sender_id: peer_id,
                    snap,
                };
                self.broadcast_to_peers(&relay, Some(peer_id));
            }
            NetPacket::AppearanceUpdate {
                seq, appearance, ..
            } => {
                let ack = NetPacket::ReliableAck { seq };
                self.send_packet_to(from_addr, &ack);
                let clean = appearance.sanitized();
                let is_new = self
                    .peers
                    .get_mut(&peer_id)
                    .map(|p| {
                        let fresh = p.seen_reliable.record_if_new(seq);
                        if fresh {
                            p.appearance = clean.clone();
                        }
                        fresh
                    })
                    .unwrap_or(false);
                if is_new {
                    self.send_reliable_appearance(peer_id, &clean, Some(peer_id));
                    out_events.push(NetSessionEvent::PeerAppearanceChanged {
                        id: peer_id,
                        appearance: clean,
                    });
                }
            }
            NetPacket::Event { seq, event, .. } => {
                let ack = NetPacket::ReliableAck { seq };
                self.send_packet_to(from_addr, &ack);
                let is_new = self
                    .peers
                    .get_mut(&peer_id)
                    .map(|p| p.seen_reliable.record_if_new(seq))
                    .unwrap_or(false);
                if is_new && let Some(safe_event) = sanitize_event_payload(&event) {
                    if let GameplayNetEvent::PlayerTackle { target_id, .. } = &safe_event
                        && !self.is_valid_host_tackle(peer_id, *target_id)
                    {
                        return;
                    }
                    self.send_reliable_event(peer_id, &safe_event, Some(peer_id));
                    out_events.push(NetSessionEvent::Gameplay {
                        from_id: peer_id,
                        event: safe_event,
                    });
                }
            }
            NetPacket::ReliableAck { seq } => {
                self.pending_reliable
                    .retain(|p| !(p.target_id == peer_id && p.seq == seq));
            }
            NetPacket::Ping {
                nonce, sent_secs, ..
            } => {
                let pong = NetPacket::Pong {
                    sender_id: HOST_PLAYER_ID,
                    nonce,
                    echoed_sent_secs: sent_secs,
                };
                self.send_packet_to(from_addr, &pong);
            }
            NetPacket::Pong {
                nonce,
                echoed_sent_secs,
                ..
            } => {
                if let Some(rtt_ms) = self.validate_pong(nonce, echoed_sent_secs, now_secs)
                    && let Some(peer) = self.peers.get_mut(&peer_id)
                {
                    peer.ping_ms = rtt_ms;
                }
            }
            NetPacket::ElevatorCallRequest {
                building_idx,
                floor_idx,
            } => {
                out_events.push(NetSessionEvent::ElevatorCallRequest {
                    from_id: peer_id,
                    building_idx,
                    floor_idx,
                });
            }
            _ => {}
        }
    }

    fn is_valid_host_tackle(&self, sender_id: PlayerId, target_id: PlayerId) -> bool {
        if sender_id == target_id {
            return false;
        }
        let Some(sender) = self.peers.get(&sender_id) else {
            return false;
        };
        if !sender.has_snap {
            return false;
        }
        let target_pos = if target_id == HOST_PLAYER_ID {
            self.local_snapshot.pos_m
        } else {
            let Some(target) = self.peers.get(&target_id) else {
                return false;
            };
            if !target.has_snap {
                return false;
            }
            target.target_snap.pos_m
        };
        let max_sq = TACKLE_MAX_SYNC_DIST_M * TACKLE_MAX_SYNC_DIST_M;
        dist_sq_3(sender.target_snap.pos_m, target_pos) <= max_sq
    }

    #[allow(clippy::too_many_arguments)]
    fn handle_join_request(
        &mut self,
        from_addr: SocketAddr,
        nonce: u32,
        game_version: String,
        content_compat_hash: u32,
        platform_tag: String,
        appearance: PlayerAppearance,
        now_secs: f64,
        local_world_secs: f64,
        out_events: &mut Vec<NetSessionEvent>,
    ) {
        if game_version != self.identity.game_version {
            let reject = NetPacket::JoinReject {
                nonce,
                reason: format!(
                    "Version mismatch: host uses Frizzy Foe v{}, you use v{game_version}. Update both games to the same version!",
                    self.identity.game_version
                ),
            };
            self.send_packet_to(from_addr, &reject);
            return;
        }
        if content_compat_hash != self.identity.content_compat_hash {
            let reject = NetPacket::JoinReject {
                nonce,
                reason: format!(
                    "Content mismatch: host v{} (hash {:#010x}) differs from client v{game_version} (hash {content_compat_hash:#010x}). Update both builds!",
                    self.identity.game_version, self.identity.content_compat_hash
                ),
            };
            self.send_packet_to(from_addr, &reject);
            return;
        }

        if let Some(&existing_id) = self.addr_to_id.get(&from_addr) {
            let same_nonce = self
                .peers
                .get(&existing_id)
                .is_some_and(|p| p.join_nonce == nonce);
            if same_nonce {
                self.send_join_accept_to(from_addr, nonce, existing_id, local_world_secs);
                return;
            }
            // Same SocketAddr reconnecting with a new nonce: cleanly evict the old ghost peer
            // so its timeout never deletes the fresh peer's `addr_to_id` mapping.
            if let Some(old_peer) = self.peers.remove(&existing_id) {
                self.addr_to_id.remove(&from_addr);
                self.pending_reliable.retain(|p| p.target_id != existing_id);
                let left = NetPacket::PeerLeft {
                    id: existing_id,
                    reason: "Reconnected".to_string(),
                };
                self.broadcast_to_peers(&left, None);
                out_events.push(NetSessionEvent::PeerLeft {
                    id: existing_id,
                    name: old_peer.appearance.name,
                    reason: "Reconnected".to_string(),
                });
            } else {
                self.addr_to_id.remove(&from_addr);
            }
        }

        if 1 + self.peers.len() >= usize::from(self.max_players) {
            let reject = NetPacket::JoinReject {
                nonce,
                reason: "Session is full".to_string(),
            };
            self.send_packet_to(from_addr, &reject);
            return;
        }

        let assigned_id = self.alloc_peer_id();
        let clean_app = appearance.sanitized();
        let peer = RemotePeerState::new(
            assigned_id,
            from_addr,
            nonce,
            platform_tag.clone(),
            clean_app.clone(),
            UNKNOWN_LANDMARK_ID,
            Some(now_secs),
        );
        let summary = peer.summary();
        self.peers.insert(assigned_id, peer);
        self.addr_to_id.insert(from_addr, assigned_id);

        if !self.send_join_accept_to(from_addr, nonce, assigned_id, local_world_secs) {
            // Roll back cleanly if JoinAccept somehow failed to encode even after splitting.
            self.peers.remove(&assigned_id);
            self.addr_to_id.remove(&from_addr);
            let reject = NetPacket::JoinReject {
                nonce,
                reason: "Unable to serialize session roster".to_string(),
            };
            self.send_packet_to(from_addr, &reject);
            return;
        }

        let joined = NetPacket::PeerJoined {
            id: assigned_id,
            platform_tag,
            appearance: clean_app,
            landmark_id: UNKNOWN_LANDMARK_ID,
        };
        self.broadcast_to_peers(&joined, Some(assigned_id));
        out_events.push(NetSessionEvent::PeerJoined { peer: summary });
    }

    fn send_join_accept_to(
        &mut self,
        addr: SocketAddr,
        nonce: u32,
        assigned_id: PlayerId,
        world_secs: f64,
    ) -> bool {
        if socket_for_addr(self.socket.as_ref(), self.socket_v6.as_ref(), addr).is_none() {
            return false;
        }
        let full_accept = self.build_join_accept(nonce, assigned_id, world_secs);
        if encode_packet_with_version(&full_accept, self.identity.protocol_version, &mut self.send_buf)
            .is_ok()
        {
            if let Some(sock) = socket_for_addr(self.socket.as_ref(), self.socket_v6.as_ref(), addr)
            {
                let _ = sock.send_to(&self.send_buf, addr);
            }
            return true;
        }

        // Full roster exceeded MAX_PACKET_BYTES (e.g. 8 players with 4-byte UTF-8 names):
        // send a minimal JoinAccept (host + joining client) followed by individual PeerJoined packets.
        let mut minimal_roster = Vec::with_capacity(2);
        minimal_roster.push(JoinRosterEntry {
            id: HOST_PLAYER_ID,
            platform_tag: self.identity.platform_tag.clone(),
            appearance: self.local_appearance.clone(),
            landmark_id: self.local_landmark_id,
        });
        if let Some(self_peer) = self.peers.get(&assigned_id) {
            minimal_roster.push(JoinRosterEntry {
                id: self_peer.id,
                platform_tag: self_peer.platform_tag.clone(),
                appearance: self_peer.appearance.clone(),
                landmark_id: self_peer.landmark_id,
            });
        }
        let minimal_accept = NetPacket::JoinAccept {
            nonce,
            assigned_id,
            host_name: self.local_appearance.name.clone(),
            host_game_version: self.identity.game_version.clone(),
            host_platform: self.identity.platform_tag.clone(),
            content_compat_hash: self.identity.content_compat_hash,
            world_secs,
            roster: minimal_roster,
        };
        if encode_packet_with_version(&minimal_accept, self.identity.protocol_version, &mut self.send_buf)
            .is_err()
        {
            return false;
        }
        if let Some(sock) = socket_for_addr(self.socket.as_ref(), self.socket_v6.as_ref(), addr) {
            let _ = sock.send_to(&self.send_buf, addr);
        }

        let extras: Vec<NetPacket> = self
            .peers
            .values()
            .filter(|p| p.id != assigned_id)
            .map(|p| NetPacket::PeerJoined {
                id: p.id,
                platform_tag: p.platform_tag.clone(),
                appearance: p.appearance.clone(),
                landmark_id: p.landmark_id,
            })
            .collect();
        for pkt in &extras {
            if encode_packet_with_version(pkt, self.identity.protocol_version, &mut self.send_buf)
                .is_ok()
                && let Some(sock) =
                    socket_for_addr(self.socket.as_ref(), self.socket_v6.as_ref(), addr)
            {
                let _ = sock.send_to(&self.send_buf, addr);
            }
        }
        true
    }

    fn build_join_accept(
        &self,
        nonce: u32,
        assigned_id: PlayerId,
        world_secs: f64,
    ) -> NetPacket {
        let mut roster = Vec::with_capacity(1 + self.peers.len());
        roster.push(JoinRosterEntry {
            id: HOST_PLAYER_ID,
            platform_tag: self.identity.platform_tag.clone(),
            appearance: self.local_appearance.clone(),
            landmark_id: self.local_landmark_id,
        });
        for peer in self.peers.values() {
            roster.push(JoinRosterEntry {
                id: peer.id,
                platform_tag: peer.platform_tag.clone(),
                appearance: peer.appearance.clone(),
                landmark_id: peer.landmark_id,
            });
        }
        NetPacket::JoinAccept {
            nonce,
            assigned_id,
            host_name: self.local_appearance.name.clone(),
            host_game_version: self.identity.game_version.clone(),
            host_platform: self.identity.platform_tag.clone(),
            content_compat_hash: self.identity.content_compat_hash,
            world_secs,
            roster,
        }
    }

    fn alloc_peer_id(&mut self) -> PlayerId {
        loop {
            let candidate = self.next_peer_id;
            self.next_peer_id = self.next_peer_id.wrapping_add(1);
            if candidate > HOST_PLAYER_ID && !self.peers.contains_key(&candidate) {
                return candidate;
            }
        }
    }

    fn handle_client_packet(
        &mut self,
        from_addr: SocketAddr,
        pkt: NetPacket,
        now_secs: f64,
        out_events: &mut Vec<NetSessionEvent>,
    ) {
        if self.server_addr != Some(from_addr) {
            return;
        }
        if let Some(host_peer) = self.peers.get_mut(&HOST_PLAYER_ID) {
            host_peer.last_heard_secs = Some(now_secs);
        }

        match pkt {
            NetPacket::PeerJoined {
                id,
                platform_tag,
                appearance,
                landmark_id,
            } => {
                if id == self.local_id || id == 0 {
                    return;
                }
                let peer = RemotePeerState::new(
                    id,
                    from_addr,
                    0,
                    platform_tag,
                    appearance,
                    landmark_id,
                    Some(now_secs),
                );
                let summary = peer.summary();
                self.peers.insert(id, peer);
                out_events.push(NetSessionEvent::PeerJoined { peer: summary });
            }
            NetPacket::PeerLeft { id, reason } => {
                if id == self.local_id {
                    self.last_error = reason.clone();
                    self.disconnect();
                    out_events.push(NetSessionEvent::Disconnected { reason });
                } else if let Some(peer) = self.peers.remove(&id) {
                    out_events.push(NetSessionEvent::PeerLeft {
                        id,
                        name: peer.appearance.name,
                        reason,
                    });
                }
            }
            NetPacket::Kick { reason } => {
                self.last_error = reason.clone();
                self.disconnect();
                out_events.push(NetSessionEvent::Disconnected { reason });
            }
            NetPacket::Leave { sender_id, reason } if sender_id == HOST_PLAYER_ID => {
                let msg = if reason.is_empty() {
                    "Host ended session".to_string()
                } else {
                    reason
                };
                self.last_error = msg.clone();
                self.disconnect();
                out_events.push(NetSessionEvent::Disconnected { reason: msg });
            }
            NetPacket::Snapshot {
                seq,
                sender_id,
                snap,
            } => {
                if sender_id == self.local_id {
                    return;
                }
                if let Some(peer) = self.peers.get_mut(&sender_id) {
                    peer.ingest_snapshot(seq, snap);
                }
            }
            NetPacket::AppearanceUpdate {
                seq,
                id,
                appearance,
            } => {
                let ack = NetPacket::ReliableAck { seq };
                self.send_packet_to(from_addr, &ack);
                let is_new = self
                    .peers
                    .get_mut(&HOST_PLAYER_ID)
                    .map(|h| h.seen_reliable.record_if_new(seq))
                    .unwrap_or(true);
                if is_new && id != self.local_id {
                    let clean = appearance.sanitized();
                    if let Some(peer) = self.peers.get_mut(&id) {
                        peer.appearance = clean.clone();
                    }
                    if id == HOST_PLAYER_ID {
                        self.host_name = clean.name.clone();
                    }
                    out_events.push(NetSessionEvent::PeerAppearanceChanged {
                        id,
                        appearance: clean,
                    });
                }
            }
            NetPacket::Event {
                seq,
                from_id,
                event,
            } => {
                let ack = NetPacket::ReliableAck { seq };
                self.send_packet_to(from_addr, &ack);
                let is_new = self
                    .peers
                    .get_mut(&HOST_PLAYER_ID)
                    .map(|h| h.seen_reliable.record_if_new(seq))
                    .unwrap_or(true);
                if is_new && from_id != self.local_id {
                    out_events.push(NetSessionEvent::Gameplay { from_id, event });
                }
            }
            NetPacket::ReliableAck { seq } => {
                self.pending_reliable
                    .retain(|p| !(p.target_id == HOST_PLAYER_ID && p.seq == seq));
            }
            NetPacket::Ping {
                nonce, sent_secs, ..
            } => {
                let pong = NetPacket::Pong {
                    sender_id: self.local_id,
                    nonce,
                    echoed_sent_secs: sent_secs,
                };
                self.send_packet_to(from_addr, &pong);
            }
            NetPacket::Pong {
                nonce,
                echoed_sent_secs,
                ..
            } => {
                if let Some(rtt_ms) = self.validate_pong(nonce, echoed_sent_secs, now_secs) {
                    self.ping_ms = rtt_ms;
                    if let Some(host_peer) = self.peers.get_mut(&HOST_PLAYER_ID) {
                        host_peer.ping_ms = rtt_ms;
                    }
                }
            }
            NetPacket::WorldClockSync { world_secs } => {
                out_events.push(NetSessionEvent::WorldClockSync { world_secs });
            }
            NetPacket::WorldStateSync { state } => {
                out_events.push(NetSessionEvent::WorldStateSync { state });
            }
            NetPacket::ElevatorStatesSync { states } => {
                out_events.push(NetSessionEvent::ElevatorStatesSync { states });
            }
            _ => {}
        }
    }

    fn tick_connecting(&mut self, now_secs: f64, out_events: &mut Vec<NetSessionEvent>) {
        let started = *self.connect_started_secs.get_or_insert(now_secs);
        if now_secs - started >= CONNECT_TIMEOUT_SECS {
            let reason = "Connection timed out".to_string();
            self.last_error = reason.clone();
            self.disconnect();
            out_events.push(NetSessionEvent::ConnectionFailed { reason });
            return;
        }
        if now_secs - self.last_connect_tx_secs >= CONNECT_RETRY_INTERVAL_SECS {
            self.last_connect_tx_secs = now_secs;
            if let Some(addr) = self.server_addr {
                let req = self.build_join_request(self.connect_nonce);
                self.send_packet_to(addr, &req);
            }
        }
    }

    fn tick_host(
        &mut self,
        now_secs: f64,
        local_world_secs: f64,
        out_events: &mut Vec<NetSessionEvent>,
    ) {
        let mut timed_out = Vec::new();
        for (&id, peer) in &self.peers {
            let last = peer.last_heard_secs.unwrap_or(now_secs);
            if now_secs - last >= PEER_TIMEOUT_SECS {
                timed_out.push(id);
            }
        }
        for id in timed_out {
            if let Some(peer) = self.peers.remove(&id) {
                self.addr_to_id.remove(&peer.addr);
                self.pending_reliable.retain(|p| p.target_id != id);
                let left = NetPacket::PeerLeft {
                    id,
                    reason: "Timed out".to_string(),
                };
                self.send_packet_to(peer.addr, &left);
                self.broadcast_to_peers(&left, None);
                out_events.push(NetSessionEvent::PeerLeft {
                    id,
                    name: peer.appearance.name,
                    reason: "Timed out".to_string(),
                });
            }
        }

        if now_secs - self.last_snapshot_tx_secs >= SNAPSHOT_INTERVAL_SECS {
            self.last_snapshot_tx_secs = now_secs;
            let seq = self.next_snapshot_seq;
            self.next_snapshot_seq = self.next_snapshot_seq.wrapping_add(1).max(1);
            let pkt = NetPacket::Snapshot {
                seq,
                sender_id: HOST_PLAYER_ID,
                snap: self.local_snapshot,
            };
            self.broadcast_to_peers(&pkt, None);
        }

        if now_secs - self.last_ping_tx_secs >= PING_INTERVAL_SECS {
            self.last_ping_tx_secs = now_secs;
            let nonce = self.next_ping_nonce.max(1);
            self.next_ping_nonce = self.next_ping_nonce.wrapping_add(1).max(1);
            self.record_sent_ping(nonce, now_secs);
            let ping = NetPacket::Ping {
                sender_id: HOST_PLAYER_ID,
                nonce,
                sent_secs: now_secs,
            };
            self.broadcast_to_peers(&ping, None);
        }

        if now_secs - self.last_clock_sync_tx_secs >= CLOCK_SYNC_INTERVAL_SECS {
            self.last_clock_sync_tx_secs = now_secs;
            let sync = NetPacket::WorldClockSync {
                world_secs: local_world_secs,
            };
            self.broadcast_to_peers(&sync, None);
        }

        if now_secs - self.last_beacon_tx_secs >= LAN_BEACON_INTERVAL_SECS {
            self.last_beacon_tx_secs = now_secs;
            self.send_lan_beacon();
        }
    }

    fn tick_client(&mut self, now_secs: f64, out_events: &mut Vec<NetSessionEvent>) {
        let Some(server_addr) = self.server_addr else {
            return;
        };

        if let Some(host_peer) = self.peers.get(&HOST_PLAYER_ID) {
            let last = host_peer.last_heard_secs.unwrap_or(now_secs);
            if now_secs - last >= PEER_TIMEOUT_SECS {
                let reason = "Lost connection to host".to_string();
                self.last_error = reason.clone();
                self.disconnect();
                out_events.push(NetSessionEvent::Disconnected { reason });
                return;
            }
        }

        if now_secs - self.last_snapshot_tx_secs >= SNAPSHOT_INTERVAL_SECS {
            self.last_snapshot_tx_secs = now_secs;
            let seq = self.next_snapshot_seq;
            self.next_snapshot_seq = self.next_snapshot_seq.wrapping_add(1).max(1);
            let pkt = NetPacket::Snapshot {
                seq,
                sender_id: self.local_id,
                snap: self.local_snapshot,
            };
            self.send_packet_to(server_addr, &pkt);
        }

        if now_secs - self.last_ping_tx_secs >= PING_INTERVAL_SECS {
            self.last_ping_tx_secs = now_secs;
            let nonce = self.next_ping_nonce.max(1);
            self.next_ping_nonce = self.next_ping_nonce.wrapping_add(1).max(1);
            self.record_sent_ping(nonce, now_secs);
            let ping = NetPacket::Ping {
                sender_id: self.local_id,
                nonce,
                sent_secs: now_secs,
            };
            self.send_packet_to(server_addr, &ping);
        }
    }

    fn send_lan_beacon(&mut self) {
        let Some(ref tx) = self.lan_tx_socket else {
            return;
        };
        let Some(game_port) = self.bound_port else {
            return;
        };
        let beacon = NetPacket::LanBeacon {
            host_instance_id: self.host_instance_id,
            host_name: self.local_appearance.name.clone(),
            game_version: self.identity.game_version.clone(),
            content_compat_hash: self.identity.content_compat_hash,
            host_platform: self.identity.platform_tag.clone(),
            game_port,
            player_count: (1 + self.peers.len()).min(usize::from(u8::MAX)) as u8,
            max_players: self.max_players,
        };
        if encode_packet_with_version(&beacon, self.identity.protocol_version, &mut self.send_buf)
            .is_err()
        {
            return;
        }
        let bcast = SocketAddrV4::new(Ipv4Addr::BROADCAST, self.lan_discovery_port);
        let loopback = SocketAddrV4::new(Ipv4Addr::LOCALHOST, self.lan_discovery_port);
        let _ = tx.send_to(&self.send_buf, bcast);
        let _ = tx.send_to(&self.send_buf, loopback);
        if let Some(subnet_bcast) = directed_subnet_broadcast(self.local_lan_ip) {
            let _ = tx.send_to(
                &self.send_buf,
                SocketAddrV4::new(subnet_bcast, self.lan_discovery_port),
            );
        }
    }
}

#[allow(dead_code)]
fn _default_port_hint() -> u16 {
    DEFAULT_MP_PORT
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::FerretStateFlags;

    fn app(name: &str, color_idx: u8, gear0: u16) -> PlayerAppearance {
        PlayerAppearance {
            name: name.to_string(),
            color_idx,
            equipped_gear: [gear0, u16::MAX, u16::MAX, u16::MAX, u16::MAX],
        }
    }

    fn pump_pair(
        host: &mut MultiplayerSession,
        clients: &mut [&mut MultiplayerSession],
        now_secs: f64,
        host_events: &mut Vec<NetSessionEvent>,
        client_events: &mut [Vec<NetSessionEvent>],
    ) {
        for _ in 0..4 {
            std::thread::sleep(std::time::Duration::from_millis(2));
            host.poll(1.0 / 60.0, now_secs, now_secs, host_events);
            for (c, ev) in clients.iter_mut().zip(client_events.iter_mut()) {
                c.poll(1.0 / 60.0, now_secs, now_secs, ev);
            }
        }
    }

    #[test]
    fn host_and_two_clients_handshake_relay_snapshots_gear_and_events() {
        let mut host = MultiplayerSession::new();
        host.set_build_identity_for_test(GAME_VERSION, PROTOCOL_VERSION, CONTENT_COMPAT_HASH, "Linux");
        let port = host
            .start_host(0, 4, app("Host", 0, 1))
            .expect("host bind");
        let join_code = encode_join_code(Ipv4Addr::LOCALHOST, port);

        let mut c1 = MultiplayerSession::new();
        c1.set_build_identity_for_test(GAME_VERSION, PROTOCOL_VERSION, CONTENT_COMPAT_HASH, "Windows");
        let mut c2 = MultiplayerSession::new();
        c2.set_build_identity_for_test(GAME_VERSION, PROTOCOL_VERSION, CONTENT_COMPAT_HASH, "macOS");
        c1.start_join(&join_code, app("Alice", 2, 5))
            .expect("c1 join");
        c2.start_join(&join_code, app("Bob", 4, 9))
            .expect("c2 join");

        let mut h_ev = Vec::new();
        let mut c_ev = vec![Vec::new(), Vec::new()];
        pump_pair(&mut host, &mut [&mut c1, &mut c2], 10.0, &mut h_ev, &mut c_ev);

        assert_eq!(c1.role(), SessionRole::Client);
        assert_eq!(c2.role(), SessionRole::Client);
        assert_eq!(host.peer_count(), 3);
        assert_eq!(c1.peer_count(), 3);
        assert_eq!(c2.peer_count(), 3);

        // Verify cross-platform tags propagate to host and peers.
        let host_snap = host.build_ui_snapshot();
        assert!(host_snap.roster.iter().any(|r| r.name == "Alice" && r.platform_tag == "Windows"));
        assert!(host_snap.roster.iter().any(|r| r.name == "Bob" && r.platform_tag == "macOS"));
        assert!(host_snap.roster.iter().any(|r| r.name == "Host" && r.platform_tag == "Linux"));

        let c1_id = c1.local_id();
        let c2_id = c2.local_id();

        c1.submit_local_snapshot(FerretNetSnapshot {
            pos_m: [10.0, 2.0, -4.0],
            vel_mps: [1.0, 0.0, 0.0],
            yaw_rad: 0.75,
            flags: FerretStateFlags(FerretStateFlags::ON_FLOOR | FerretStateFlags::SPRINTING),
            ..FerretNetSnapshot::default()
        });
        h_ev.clear();
        c_ev[0].clear();
        c_ev[1].clear();
        pump_pair(&mut host, &mut [&mut c1, &mut c2], 10.1, &mut h_ev, &mut c_ev);

        assert_eq!(c2.sample_remote_pose(c1_id, 0.016).expect("c2 pose").pos_m, [10.0, 2.0, -4.0]);

        c1.submit_local_snapshot(FerretNetSnapshot {
            pos_m: [60.0, 2.0, -4.0],
            ..FerretNetSnapshot::default()
        });
        pump_pair(&mut host, &mut [&mut c1, &mut c2], 10.2, &mut h_ev, &mut c_ev);
        assert_eq!(c2.sample_remote_pose(c1_id, 0.016).expect("warped").pos_m, [60.0, 2.0, -4.0]);

        c1.set_local_appearance(app("AlicePro", 5, 22));
        h_ev.clear();
        c_ev[0].clear();
        c_ev[1].clear();
        pump_pair(&mut host, &mut [&mut c1, &mut c2], 10.3, &mut h_ev, &mut c_ev);
        assert!(c_ev[1].iter().any(|e| matches!(
            e,
            NetSessionEvent::PeerAppearanceChanged { id, appearance }
            if *id == c1_id && appearance.equipped_gear[0] == 22
        )));
        assert!(!c_ev[0].iter().any(|e| matches!(e, NetSessionEvent::PeerAppearanceChanged { .. })));

        let evt = GameplayNetEvent::ChaosScored {
            points: 300,
            label: "Crash".to_string(),
        };
        c1.send_gameplay_event(evt.clone());
        h_ev.clear();
        c_ev[0].clear();
        c_ev[1].clear();
        pump_pair(&mut host, &mut [&mut c1, &mut c2], 10.4, &mut h_ev, &mut c_ev);
        assert!(c_ev[1].iter().any(|e| matches!(
            e,
            NetSessionEvent::Gameplay { from_id, event } if *from_id == c1_id && *event == evt
        )));
        assert!(!c_ev[0].iter().any(|e| matches!(e, NetSessionEvent::Gameplay { .. })));

        assert!(host.kick_peer(c2_id));
        pump_pair(&mut host, &mut [&mut c1, &mut c2], 10.5, &mut h_ev, &mut c_ev);
        assert_eq!(c2.role(), SessionRole::Offline);
        assert_eq!(host.peer_count(), 2);

        c1.disconnect();
        host.poll(1.0 / 60.0, 10.6, 10.6, &mut h_ev);
        assert_eq!(host.peer_count(), 1);
    }

    #[test]
    fn version_content_and_protocol_mismatches_reject_immediately() {
        let mut host = MultiplayerSession::new();
        host.set_build_identity_for_test("0.1.0", 1, CONTENT_COMPAT_HASH, "Linux");
        let port = host.start_host(0, 4, app("Host", 0, u16::MAX)).expect("host");
        let target = format!("127.0.0.1:{port}");

        // 1. Game version mismatch.
        let mut wrong_ver = MultiplayerSession::new();
        wrong_ver.set_build_identity_for_test("0.2.0", 1, CONTENT_COMPAT_HASH, "Windows");
        wrong_ver.start_join(&target, app("Old", 1, u16::MAX)).expect("start");
        let mut h_ev = Vec::new();
        let mut c_ev = vec![Vec::new()];
        pump_pair(&mut host, &mut [&mut wrong_ver], 1.0, &mut h_ev, &mut c_ev);
        assert_eq!(wrong_ver.role(), SessionRole::Offline);
        assert!(c_ev[0].iter().any(|e| matches!(
            e,
            NetSessionEvent::ConnectionFailed { reason }
            if reason.contains("0.1.0") && reason.contains("0.2.0")
        )));

        // 2. Content compatibility hash mismatch.
        let mut wrong_hash = MultiplayerSession::new();
        wrong_hash.set_build_identity_for_test("0.1.0", 1, CONTENT_COMPAT_HASH ^ 0xFF, "Android");
        wrong_hash.start_join(&target, app("Mod", 2, u16::MAX)).expect("start");
        c_ev[0].clear();
        pump_pair(&mut host, &mut [&mut wrong_hash], 1.1, &mut h_ev, &mut c_ev);
        assert_eq!(wrong_hash.role(), SessionRole::Offline);
        assert!(c_ev[0].iter().any(|e| matches!(
            e,
            NetSessionEvent::ConnectionFailed { reason } if reason.contains("Content mismatch")
        )));

        // 3. Protocol version byte mismatch rejects immediately (not timeout!).
        let mut wrong_proto = MultiplayerSession::new();
        wrong_proto.set_build_identity_for_test("0.1.0", 99, CONTENT_COMPAT_HASH, "macOS");
        wrong_proto.start_join(&target, app("Proto", 3, u16::MAX)).expect("start");
        c_ev[0].clear();
        pump_pair(&mut host, &mut [&mut wrong_proto], 1.2, &mut h_ev, &mut c_ev);
        assert_eq!(wrong_proto.role(), SessionRole::Offline);
        assert!(c_ev[0].iter().any(|e| matches!(
            e,
            NetSessionEvent::ConnectionFailed { reason }
            if reason.contains("protocol v1") && reason.contains("protocol v99")
        )));
    }

    #[test]
    fn max_players_rejects_extra_client() {
        let mut host = MultiplayerSession::new();
        let port = host.start_host(0, 2, app("Host", 0, u16::MAX)).expect("host");
        let target = format!("127.0.0.1:{port}");

        let mut c1 = MultiplayerSession::new();
        let mut c2 = MultiplayerSession::new();
        c1.start_join(&target, app("One", 1, u16::MAX)).expect("c1");

        let mut h_ev = Vec::new();
        let mut c_ev = vec![Vec::new(), Vec::new()];
        pump_pair(&mut host, &mut [&mut c1], 1.0, &mut h_ev, &mut c_ev[..1]);
        assert_eq!(c1.role(), SessionRole::Client);

        c2.start_join(&target, app("Two", 2, u16::MAX)).expect("c2");
        pump_pair(&mut host, &mut [&mut c1, &mut c2], 1.1, &mut h_ev, &mut c_ev);
        assert_eq!(c2.role(), SessionRole::Offline);
        assert!(c_ev[1].iter().any(|e| matches!(
            e,
            NetSessionEvent::ConnectionFailed { reason } if reason.contains("full")
        )));
    }

    #[test]
    fn peer_timeout_removes_silent_client_and_disconnects_silent_client() {
        let mut host = MultiplayerSession::new();
        let port = host.start_host(0, 4, app("Host", 0, u16::MAX)).expect("host");
        let mut c1 = MultiplayerSession::new();
        c1.start_join(&format!("127.0.0.1:{port}"), app("Ghost", 1, u16::MAX))
            .expect("join");

        let mut h_ev = Vec::new();
        let mut c_ev = vec![Vec::new()];
        pump_pair(&mut host, &mut [&mut c1], 10.0, &mut h_ev, &mut c_ev);
        assert_eq!(host.peer_count(), 2);

        h_ev.clear();
        host.poll(1.0 / 60.0, 20.0, 20.0, &mut h_ev);
        assert_eq!(host.peer_count(), 1);
        assert!(h_ev.iter().any(|e| matches!(
            e,
            NetSessionEvent::PeerLeft { reason, .. } if reason.contains("Timed out")
        )));

        c_ev[0].clear();
        c1.poll(1.0 / 60.0, 25.0, 25.0, &mut c_ev[0]);
        assert_eq!(c1.role(), SessionRole::Offline);
        assert!(c_ev[0].iter().any(|e| matches!(e, NetSessionEvent::Disconnected { .. })));
    }

    #[test]
    fn lan_beacon_marks_mismatched_versions_incompatible_and_tolerates_shared_port() {
        let probe = UdpSocket::bind("127.0.0.1:0").expect("probe");
        let disc_port = probe.local_addr().expect("addr").port();
        drop(probe);

        let mut host = MultiplayerSession::new();
        host.set_lan_discovery_port(disc_port);
        host.set_build_identity_for_test("0.1.0", 1, CONTENT_COMPAT_HASH, "Windows");
        host.start_host(0, 6, app("LanHost", 3, u16::MAX))
            .expect("host");

        let mut lobby_ok = MultiplayerSession::new();
        lobby_ok.set_lan_discovery_port(disc_port);
        lobby_ok.set_build_identity_for_test("0.1.0", 1, CONTENT_COMPAT_HASH, "Linux");
        lobby_ok.refresh_lan_discovery();

        let mut lobby_shared = MultiplayerSession::new();
        lobby_shared.set_lan_discovery_port(disc_port);
        lobby_shared.refresh_lan_discovery();

        let mut h_ev = Vec::new();
        let mut l_ev = Vec::new();
        host.poll(1.0 / 60.0, 5.0, 5.0, &mut h_ev);
        std::thread::sleep(std::time::Duration::from_millis(5));
        lobby_ok.poll(1.0 / 60.0, 5.0, 5.0, &mut l_ev);

        let snap = lobby_ok.build_ui_snapshot();
        assert_eq!(snap.lan_sessions.len(), 1);
        assert_eq!(snap.lan_sessions[0].host_name, "LanHost");
        assert_eq!(snap.lan_sessions[0].host_platform, "Windows");
        assert_eq!(snap.lan_sessions[0].host_game_version, "0.1.0");
        assert!(snap.lan_sessions[0].is_compatible);

        // Now switch lobby expectation to mismatched version and re-receive beacon.
        lobby_ok.set_build_identity_for_test("0.2.0", 1, CONTENT_COMPAT_HASH, "Linux");
        host.poll(1.0 / 60.0, 7.0, 7.0, &mut h_ev);
        std::thread::sleep(std::time::Duration::from_millis(5));
        lobby_ok.poll(1.0 / 60.0, 7.0, 7.0, &mut l_ev);
        let snap_mismatch = lobby_ok.build_ui_snapshot();
        assert_eq!(snap_mismatch.lan_sessions.len(), 1);
        assert!(!snap_mismatch.lan_sessions[0].is_compatible);

        lobby_ok.poll(1.0 / 60.0, 20.0, 20.0, &mut l_ev);
        assert!(lobby_ok.build_ui_snapshot().lan_sessions.is_empty());
    }

    #[test]
    fn duplicate_reliable_seq_is_deduplicated() {
        let mut window = SeenSeqWindow::new();
        assert!(!window.record_if_new(0));
        assert!(window.record_if_new(1));
        assert!(!window.record_if_new(1));
        assert!(window.record_if_new(2));
        // Out-of-order fresh seq within window is accepted once.
        assert!(window.record_if_new(5));
        assert!(window.record_if_new(3));
        assert!(!window.record_if_new(3));
        assert!(window.record_if_new(4));
        for i in 6..(DEDUP_WINDOW_BITS + 20) {
            assert!(window.record_if_new(i));
        }
        // Seq 1 is now older than high-water - 127 and must stay rejected.
        assert!(!window.record_if_new(1));
    }

    #[test]
    fn sample_remote_pose_and_pos_gate_on_first_snapshot() {
        let mut host = MultiplayerSession::new();
        let port = host.start_host(0, 4, app("Host", 0, u16::MAX)).expect("host");
        let mut c1 = MultiplayerSession::new();
        c1.start_join(&format!("127.0.0.1:{port}"), app("Fresh", 1, u16::MAX))
            .expect("join");

        let mut h_ev = Vec::new();
        let mut c_ev = vec![Vec::new()];
        // Drain only the handshake packets before any Snapshot timer fires? Just check PeerJoined state directly.
        for _ in 0..2 {
            std::thread::sleep(std::time::Duration::from_millis(2));
            host.poll(1.0 / 60.0, 1.0, 1.0, &mut h_ev);
        }
        let c1_id = host.remote_peer_ids()[0];
        assert!(host.sample_remote_pose(c1_id, 0.016).is_none());
        assert!(host.remote_peer_pos(c1_id).is_none());

        c1.submit_local_snapshot(FerretNetSnapshot {
            pos_m: [12.0, 3.0, -5.0],
            landmark_id: 0, // FireLookout!
            ..FerretNetSnapshot::default()
        });
        pump_pair(&mut host, &mut [&mut c1], 2.0, &mut h_ev, &mut c_ev);
        assert_eq!(
            host.remote_peer_pos(c1_id),
            Some([12.0, 3.0, -5.0])
        );
        assert_eq!(
            host.sample_remote_pose(c1_id, 0.016).expect("pose").landmark_id,
            0
        );
    }

    #[test]
    fn unknown_landmark_sentinel_preserves_fire_lookout_zero() {
        let mut sess = MultiplayerSession::new();
        sess.set_local_landmark(6);
        // Unknown sentinel leaves local_landmark_id intact.
        sess.submit_local_snapshot(FerretNetSnapshot {
            landmark_id: UNKNOWN_LANDMARK_ID,
            ..FerretNetSnapshot::default()
        });
        assert_eq!(sess.local_snapshot.landmark_id, 6);

        // FireLookout (0) is a real landmark and must overwrite 6.
        sess.submit_local_snapshot(FerretNetSnapshot {
            landmark_id: 0,
            ..FerretNetSnapshot::default()
        });
        assert_eq!(sess.local_snapshot.landmark_id, 0);
        assert_eq!(sess.local_landmark_id, 0);
    }

    #[test]
    fn reconnect_same_addr_new_nonce_evicts_ghost_peer() {
        let mut host = MultiplayerSession::new();
        let port = host.start_host(0, 2, app("Host", 0, u16::MAX)).expect("host");
        let target = format!("127.0.0.1:{port}");

        let client_sock = UdpSocket::bind("127.0.0.1:0").expect("client bind");
        client_sock.set_nonblocking(true).expect("nonblocking");
        let req1 = NetPacket::JoinRequest {
            nonce: 111,
            game_version: GAME_VERSION.to_string(),
            content_compat_hash: CONTENT_COMPAT_HASH,
            platform_tag: "Linux".to_string(),
            appearance: app("Rejoiner", 2, u16::MAX),
        };
        let mut buf = Vec::new();
        encode_packet_with_version(&req1, PROTOCOL_VERSION, &mut buf).expect("enc1");
        client_sock.send_to(&buf, &target).expect("send1");

        let mut h_ev = Vec::new();
        std::thread::sleep(std::time::Duration::from_millis(4));
        host.poll(1.0 / 60.0, 1.0, 1.0, &mut h_ev);
        assert_eq!(host.peer_count(), 2);
        let first_id = host.remote_peer_ids()[0];

        // Reconnect from exact same socket address with a NEW nonce while max_players == 2.
        let req2 = NetPacket::JoinRequest {
            nonce: 222,
            game_version: GAME_VERSION.to_string(),
            content_compat_hash: CONTENT_COMPAT_HASH,
            platform_tag: "Linux".to_string(),
            appearance: app("Rejoiner", 2, u16::MAX),
        };
        encode_packet_with_version(&req2, PROTOCOL_VERSION, &mut buf).expect("enc2");
        client_sock.send_to(&buf, &target).expect("send2");

        h_ev.clear();
        std::thread::sleep(std::time::Duration::from_millis(4));
        host.poll(1.0 / 60.0, 2.0, 2.0, &mut h_ev);
        assert_eq!(host.peer_count(), 2);
        let second_id = host.remote_peer_ids()[0];
        assert_ne!(first_id, second_id);
        assert!(h_ev.iter().any(|e| matches!(
            e,
            NetSessionEvent::PeerLeft { id, reason, .. } if *id == first_id && reason == "Reconnected"
        )));

        // Snapshot from the same address after old timeout interval still routes to second_id.
        let snap = NetPacket::Snapshot {
            seq: 1,
            sender_id: second_id,
            snap: FerretNetSnapshot {
                pos_m: [5.0, 1.0, 7.0],
                ..FerretNetSnapshot::default()
            },
        };
        encode_packet_with_version(&snap, PROTOCOL_VERSION, &mut buf).expect("enc snap");
        client_sock.send_to(&buf, &target).expect("send snap");
        std::thread::sleep(std::time::Duration::from_millis(4));
        host.poll(1.0 / 60.0, 12.0, 12.0, &mut h_ev);
        assert_eq!(host.remote_peer_pos(second_id), Some([5.0, 1.0, 7.0]));
    }

    #[test]
    fn pong_rejects_mismatched_nonce_and_future_timestamp() {
        let mut sess = MultiplayerSession::new();
        sess.record_sent_ping(42, 10.0);
        assert_eq!(sess.validate_pong(99, 10.0, 10.05), None);
        assert_eq!(sess.validate_pong(42, 11.0, 10.5), None);
        assert_eq!(sess.validate_pong(42, 9.0, 10.05), None);
        assert_eq!(sess.validate_pong(42, 10.0, 10.045), Some(45));
    }

    #[test]
    fn world_state_and_elevator_sync_and_8_player_utf8_join_work() {
        let mut host = MultiplayerSession::new();
        let port = host
            .start_host(0, MAX_PLAYERS as u8, app(&"😀".repeat(24), 0, u16::MAX))
            .expect("host");
        let target = format!("127.0.0.1:{port}");

        let mut clients: Vec<MultiplayerSession> = (0..7).map(|_| MultiplayerSession::new()).collect();
        for (i, c) in clients.iter_mut().enumerate() {
            c.start_join(&target, app(&"🦊".repeat(24), (i as u8) % 8, u16::MAX))
                .expect("join");
        }
        let mut h_ev = Vec::new();
        let mut c_ev: Vec<Vec<NetSessionEvent>> = vec![Vec::new(); 7];
        {
            let mut refs: Vec<&mut MultiplayerSession> = clients.iter_mut().collect();
            pump_pair(&mut host, &mut refs, 10.0, &mut h_ev, &mut c_ev);
        }
        assert_eq!(host.peer_count(), 8);
        for c in &clients {
            assert_eq!(c.role(), SessionRole::Client);
            assert_eq!(c.peer_count(), 8);
        }

        // WorldStateSync & ElevatorStatesSync flow Host -> Client; ElevatorCallRequest flows Client -> Host.
        let world_state = StoryWorldNetSnapshot {
            phase: 5,
            biome_moods: [1, 2, 0, 1],
            hoard_den_stage: 4,
            episode_barrier_mask: 0x0F,
            climax_flags: 0x15,
            shinies_collected_mask: 0x0F,
            shinies_deposited_mask: 0x0F,
            trophies_mask: 0x1234,
            rings_mask: 0x5678,
            secrets_mask: 0x00FF,
        };
        let elev = [ElevatorNetState {
            building_idx: 3,
            cab_y_m: 9.25,
            door_open_frac: 0.5,
            target_floor: 2,
            phase: 4,
        }];
        host.broadcast_world_state(world_state);
        host.broadcast_elevator_states(&elev);
        clients[0].send_elevator_call(3, 4);

        h_ev.clear();
        for ev in &mut c_ev {
            ev.clear();
        }
        {
            let mut refs: Vec<&mut MultiplayerSession> = clients.iter_mut().collect();
            pump_pair(&mut host, &mut refs, 10.1, &mut h_ev, &mut c_ev);
        }
        assert!(c_ev[0].iter().any(|e| matches!(
            e,
            NetSessionEvent::WorldStateSync { state } if *state == world_state
        )));
        assert!(c_ev[0].iter().any(|e| matches!(
            e,
            NetSessionEvent::ElevatorStatesSync { states } if states == &elev
        )));
        let c0_id = clients[0].local_id();
        assert!(h_ev.iter().any(|e| matches!(
            e,
            NetSessionEvent::ElevatorCallRequest { from_id, building_idx: 3, floor_idx: 4 }
            if *from_id == c0_id
        )));
    }

    #[test]
    fn client_rejects_assigned_host_player_id() {
        let fake_host = UdpSocket::bind("127.0.0.1:0").expect("fake host");
        let port = fake_host.local_addr().expect("addr").port();
        fake_host.set_nonblocking(true).expect("nb");

        let mut client = MultiplayerSession::new();
        client
            .start_join(&format!("127.0.0.1:{port}"), app("Client", 1, u16::MAX))
            .expect("join");

        std::thread::sleep(std::time::Duration::from_millis(4));
        let mut rbuf = [0_u8; RECV_BUFFER_BYTES];
        let (len, caddr) = fake_host.recv_from(&mut rbuf).expect("recv req");
        let NetPacket::JoinRequest { nonce, .. } =
            decode_packet_with_version(&rbuf[..len], PROTOCOL_VERSION).expect("dec req")
        else {
            panic!("expected JoinRequest");
        };
        let bad_accept = NetPacket::JoinAccept {
            nonce,
            assigned_id: HOST_PLAYER_ID,
            host_name: "Spoof".to_string(),
            host_game_version: GAME_VERSION.to_string(),
            host_platform: "Linux".to_string(),
            content_compat_hash: CONTENT_COMPAT_HASH,
            world_secs: 0.0,
            roster: Vec::new(),
        };
        let mut sbuf = Vec::new();
        encode_packet_with_version(&bad_accept, PROTOCOL_VERSION, &mut sbuf).expect("enc");
        fake_host.send_to(&sbuf, caddr).expect("send");

        std::thread::sleep(std::time::Duration::from_millis(4));
        let mut ev = Vec::new();
        client.poll(1.0 / 60.0, 1.0, 1.0, &mut ev);
        assert_eq!(client.role(), SessionRole::Connecting);
    }

    #[test]
    fn ipv6_loopback_join_bind_and_udp_exchange() {
        let parsed = parse_join_target("[::1]:7777").expect("parse ipv6 loopback");
        assert!(parsed.is_ipv6());
        assert_eq!(parsed.port(), 7777);

        let Ok(fake_host) = UdpSocket::bind("[::1]:0") else {
            return;
        };
        let port = fake_host.local_addr().expect("ipv6 host addr").port();
        fake_host.set_nonblocking(true).expect("nb");

        let target = format!("[::1]:{port}");
        let mut client = MultiplayerSession::new();
        client
            .start_join(&target, app("V6Client", 2, u16::MAX))
            .expect("ipv6 client join bind");
        assert_eq!(client.role(), SessionRole::Connecting);
        assert_eq!(client.join_code(), target);

        std::thread::sleep(std::time::Duration::from_millis(4));
        let mut rbuf = [0_u8; RECV_BUFFER_BYTES];
        let (len, caddr) = fake_host.recv_from(&mut rbuf).expect("recv ipv6 JoinRequest");
        assert!(caddr.is_ipv6());
        let NetPacket::JoinRequest { nonce, .. } =
            decode_packet_with_version(&rbuf[..len], PROTOCOL_VERSION).expect("dec ipv6 req")
        else {
            panic!("expected JoinRequest");
        };

        let accept = NetPacket::JoinAccept {
            nonce,
            assigned_id: HOST_PLAYER_ID + 1,
            host_name: "V6Host".to_string(),
            host_game_version: GAME_VERSION.to_string(),
            host_platform: "Linux".to_string(),
            content_compat_hash: CONTENT_COMPAT_HASH,
            world_secs: 42.0,
            roster: Vec::new(),
        };
        let mut sbuf = Vec::new();
        encode_packet_with_version(&accept, PROTOCOL_VERSION, &mut sbuf).expect("enc ipv6 accept");
        fake_host.send_to(&sbuf, caddr).expect("send ipv6 accept");

        std::thread::sleep(std::time::Duration::from_millis(4));
        let mut ev = Vec::new();
        client.poll(1.0 / 60.0, 1.0, 1.0, &mut ev);
        assert_eq!(client.role(), SessionRole::Client);
        assert_eq!(client.local_id(), HOST_PLAYER_ID + 1);
        client.disconnect();
        assert!(client.socket.is_none());
        assert!(client.socket_v6.is_none());

        // Also verify full MultiplayerSession host <-> IPv6 client handshake when the OS
        // permits binding [::]:<port> separately from 0.0.0.0:<port> (e.g. IPV6_V6ONLY=1).
        let mut host = MultiplayerSession::new();
        let host_port = host.start_host(0, 4, app("DualHost", 0, u16::MAX)).expect("host");
        if host.socket_v6.is_some() {
            let mut v6_client = MultiplayerSession::new();
            v6_client
                .start_join(&format!("[::1]:{host_port}"), app("DualClient", 3, u16::MAX))
                .expect("dual client join");
            let mut h_ev = Vec::new();
            let mut c_ev = vec![Vec::new()];
            pump_pair(&mut host, &mut [&mut v6_client], 2.0, &mut h_ev, &mut c_ev);
            assert_eq!(v6_client.role(), SessionRole::Client);
            assert_eq!(host.peer_count(), 2);
            v6_client.disconnect();
            host.disconnect();
        } else {
            host.disconnect();
        }
    }
}
