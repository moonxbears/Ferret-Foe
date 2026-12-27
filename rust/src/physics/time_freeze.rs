//! Pure-Rust canonical time dilation math and zero-steady-state-allocation deferred impulse
//! queue for Time Stop / Bullet Time abilities.
//!
//! Zero Godot imports: all math operates on `[f32; 3]` vectors in SI units (`m/s`, `N·s`,
//! `N·m·s`, dimensionless scale) and tests directly under `cargo test`.

use crate::physics::tuning::{RAGDOLL_MAX_SPEED_MPS, clamp_vec3_len};

/// Minimum allowed non-frozen world time dilation scale (`0.05×` prevents division blow-ups).
pub const TIME_SCALE_MIN: f32 = 0.05;
/// Maximum allowed world time dilation scale (`2.0×`).
pub const TIME_SCALE_MAX: f32 = 2.0;
/// Real-time world time dilation scale (`1.0×`).
pub const TIME_SCALE_NORMAL: f32 = 1.0;

/// Maximum accumulated linear impulse magnitude (`N·s`) stored per frozen chaos prop.
pub const DEFERRED_PROP_MAX_LINEAR_IMPULSE_NS: f32 = 300.0;
/// Maximum accumulated angular impulse magnitude (`N·m·s`) stored per frozen chaos prop.
pub const DEFERRED_PROP_MAX_TORQUE_IMPULSE_NMS: f32 = 36.0;
/// Maximum accumulated ragdoll launch speed (`m/s`) stored per frozen NPC.
pub const DEFERRED_NPC_MAX_LAUNCH_SPEED_MPS: f32 = RAGDOLL_MAX_SPEED_MPS;

const INITIAL_PROP_QUEUE_CAP: usize = 64;
const INITIAL_NPC_QUEUE_CAP: usize = 32;
const TIME_SCALE_EPS: f32 = 1.0e-5;
const ZERO_VEC_LEN_SQ_EPS: f32 = 1.0e-10;

/// Canonical world time-control mode applied across props, NPCs, vehicles, and world spinners
/// while the player ferret stays responsive at full speed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TimeControlMode {
    /// Real-time world simulation (`1.0×`).
    Normal,
    /// Bullet-time world dilation (`scale` clamped to `TIME_SCALE_MIN..=TIME_SCALE_MAX`).
    SlowMo { scale: f32 },
    /// Complete Time Stop: world physics bodies freeze and accumulate deferred impacts.
    Frozen,
}

impl TimeControlMode {
    /// Effective world simulation speed multiplier (`1.0` normal, `0.0` frozen).
    pub fn time_scale(self) -> f32 {
        match self {
            Self::Normal => TIME_SCALE_NORMAL,
            Self::SlowMo { scale } => sanitize_time_scale(scale),
            Self::Frozen => 0.0,
        }
    }

    /// Returns `true` when world physics are completely frozen.
    pub fn is_frozen(self) -> bool {
        matches!(self, Self::Frozen)
    }

    /// Returns `true` when world physics are running in bullet time (`< 1.0`).
    pub fn is_slow_mo(self) -> bool {
        matches!(self, Self::SlowMo { .. })
    }
}

/// Accumulated impulse payload queued on a single frozen chaos prop until Time Stop releases.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeferredPropImpulse {
    pub prop_rid_id: u64,
    pub linear_impulse: [f32; 3],
    pub torque_impulse: [f32; 3],
    pub hit_count: u32,
    /// True when any queued impulse originated from a remote multiplayer peer (`WorldRadialImpulse`),
    /// so releasing Time Stop suppresses local `ImpactEvent` scoring/rebroadcast on that prop.
    pub from_remote: bool,
}

/// Accumulated ragdoll launch payload queued on a single frozen NPC until Time Stop releases.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeferredNpcHit {
    pub npc_id: u64,
    pub launch_vel: [f32; 3],
    pub hit_count: u32,
}

/// Reusable, pre-allocated queue storing stacked Time Stop impacts for props and NPCs.
///
/// Internal `Vec` buffers retain their capacity across `clear()`, `drain_props()`, and
/// `drain_npcs()`, so recording hits during repeated Time Stop bursts performs zero
/// steady-state heap allocations.
#[derive(Debug, Clone)]
pub struct DeferredTimeStopQueue {
    props: Vec<DeferredPropImpulse>,
    npcs: Vec<DeferredNpcHit>,
}

impl Default for DeferredTimeStopQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl DeferredTimeStopQueue {
    /// Create a new queue with pre-allocated prop and NPC scratch capacity.
    pub fn new() -> Self {
        Self {
            props: Vec::with_capacity(INITIAL_PROP_QUEUE_CAP),
            npcs: Vec::with_capacity(INITIAL_NPC_QUEUE_CAP),
        }
    }

    /// Record or accumulate a linear + torque impulse on a frozen prop identified by `prop_rid_id`.
    ///
    /// Non-finite or zero-energy inputs are ignored safely, and accumulated vectors are clamped
    /// to [`DEFERRED_PROP_MAX_LINEAR_IMPULSE_NS`] and [`DEFERRED_PROP_MAX_TORQUE_IMPULSE_NMS`].
    pub fn record_prop_impulse(
        &mut self,
        prop_rid_id: u64,
        lin_imp: [f32; 3],
        torque_imp: [f32; 3],
    ) {
        self.record_prop_impulse_inner(prop_rid_id, lin_imp, torque_imp, false);
    }

    /// Record or accumulate a remote-origin impulse on a frozen prop so releasing Time Stop
    /// applies the launch without triggering duplicate local chaos scoring/rebroadcast.
    pub fn record_remote_prop_impulse(
        &mut self,
        prop_rid_id: u64,
        lin_imp: [f32; 3],
        torque_imp: [f32; 3],
    ) {
        self.record_prop_impulse_inner(prop_rid_id, lin_imp, torque_imp, true);
    }

    fn record_prop_impulse_inner(
        &mut self,
        prop_rid_id: u64,
        lin_imp: [f32; 3],
        torque_imp: [f32; 3],
        from_remote: bool,
    ) {
        let safe_lin = clamp_vec3_len(lin_imp, DEFERRED_PROP_MAX_LINEAR_IMPULSE_NS);
        let safe_torque = clamp_vec3_len(torque_imp, DEFERRED_PROP_MAX_TORQUE_IMPULSE_NMS);
        if vec3_len_sq(safe_lin) <= ZERO_VEC_LEN_SQ_EPS
            && vec3_len_sq(safe_torque) <= ZERO_VEC_LEN_SQ_EPS
        {
            return;
        }
        if let Some(entry) = self.props.iter_mut().find(|e| e.prop_rid_id == prop_rid_id) {
            entry.linear_impulse = clamp_vec3_len(
                vec3_add(entry.linear_impulse, safe_lin),
                DEFERRED_PROP_MAX_LINEAR_IMPULSE_NS,
            );
            entry.torque_impulse = clamp_vec3_len(
                vec3_add(entry.torque_impulse, safe_torque),
                DEFERRED_PROP_MAX_TORQUE_IMPULSE_NMS,
            );
            entry.hit_count = entry.hit_count.saturating_add(1);
            entry.from_remote |= from_remote;
            return;
        }
        self.props.push(DeferredPropImpulse {
            prop_rid_id,
            linear_impulse: safe_lin,
            torque_impulse: safe_torque,
            hit_count: 1,
            from_remote,
        });
    }

    /// Record or accumulate a ragdoll launch velocity on a frozen NPC identified by `npc_id`.
    ///
    /// Non-finite or zero-length velocities are ignored safely, and accumulated speed is clamped
    /// strictly to [`DEFERRED_NPC_MAX_LAUNCH_SPEED_MPS`].
    pub fn record_npc_hit(&mut self, npc_id: u64, launch_vel: [f32; 3]) {
        let safe_vel = clamp_vec3_len(launch_vel, DEFERRED_NPC_MAX_LAUNCH_SPEED_MPS);
        if vec3_len_sq(safe_vel) <= ZERO_VEC_LEN_SQ_EPS {
            return;
        }
        if let Some(entry) = self.npcs.iter_mut().find(|e| e.npc_id == npc_id) {
            entry.launch_vel = clamp_vec3_len(
                vec3_add(entry.launch_vel, safe_vel),
                DEFERRED_NPC_MAX_LAUNCH_SPEED_MPS,
            );
            entry.hit_count = entry.hit_count.saturating_add(1);
            return;
        }
        self.npcs.push(DeferredNpcHit {
            npc_id,
            launch_vel: safe_vel,
            hit_count: 1,
        });
    }

    /// Total stacked hits recorded across all queued props and NPCs.
    pub fn total_hit_count(&self) -> u32 {
        let prop_hits = self
            .props
            .iter()
            .fold(0_u32, |acc, e| acc.saturating_add(e.hit_count));
        self.npcs
            .iter()
            .fold(prop_hits, |acc, e| acc.saturating_add(e.hit_count))
    }

    /// Number of unique frozen props holding queued impulses.
    pub fn prop_target_count(&self) -> usize {
        self.props.len()
    }

    /// Number of unique frozen NPCs holding queued ragdoll launches.
    pub fn npc_target_count(&self) -> usize {
        self.npcs.len()
    }

    /// Returns `true` when zero prop and NPC impacts are queued.
    pub fn is_empty(&self) -> bool {
        self.props.is_empty() && self.npcs.is_empty()
    }

    /// Borrow currently queued prop impulses without consuming them (e.g. for charge-marker VFX).
    pub fn props(&self) -> &[DeferredPropImpulse] {
        &self.props
    }

    /// Borrow currently queued NPC launches without consuming them (e.g. for charge-marker VFX).
    pub fn npcs(&self) -> &[DeferredNpcHit] {
        &self.npcs
    }

    /// Drain all queued prop impulses while preserving internal backing capacity.
    pub fn drain_props(&mut self) -> std::vec::Drain<'_, DeferredPropImpulse> {
        self.props.drain(..)
    }

    /// Drain all queued NPC launches while preserving internal backing capacity.
    pub fn drain_npcs(&mut self) -> std::vec::Drain<'_, DeferredNpcHit> {
        self.npcs.drain(..)
    }

    /// Clear all queued prop and NPC impacts while keeping allocated buffer capacities intact.
    pub fn clear(&mut self) {
        self.props.clear();
        self.npcs.clear();
    }
}

/// Sanitize a world time-dilation scale factor into `TIME_SCALE_MIN..=TIME_SCALE_MAX`, falling
/// back to `1.0` for non-finite inputs.
pub fn sanitize_time_scale(scale: f32) -> f32 {
    if !scale.is_finite() {
        return TIME_SCALE_NORMAL;
    }
    scale.clamp(TIME_SCALE_MIN, TIME_SCALE_MAX)
}

/// Combine an ability world time scale with a story/cinematic time scale, choosing the slower
/// factor while preserving exact `0.0` freeze when either source is frozen.
pub fn combine_world_time_scales(ability_scale: f32, story_scale: f32) -> f32 {
    if (ability_scale.is_finite() && ability_scale <= 0.0)
        || (story_scale.is_finite() && story_scale <= 0.0)
    {
        return 0.0;
    }
    sanitize_time_scale(ability_scale).min(sanitize_time_scale(story_scale))
}

/// Rescale a live simulation velocity cleanly across a time-dilation transition `prev_scale -> new_scale`.
///
/// Preserves exact ballistic trajectories under fixed-tick Jolt integration when paired with
/// [`gravity_scale_for_time_dilation`]: $v_{\text{new}} = v \cdot (s_{\text{new}} / s_{\text{prev}})$.
pub fn scale_velocity_for_time_dilation(
    vel: [f32; 3],
    prev_scale: f32,
    new_scale: f32,
) -> [f32; 3] {
    if !vec3_is_finite(vel) {
        return [0.0; 3];
    }
    let prev = sanitize_time_scale(prev_scale);
    let next = sanitize_time_scale(new_scale);
    if (next - prev).abs() <= TIME_SCALE_EPS {
        return vel;
    }
    let ratio = next / prev;
    [vel[0] * ratio, vel[1] * ratio, vel[2] * ratio]
}

/// Compute the Jolt `gravity_scale` multiplier for a dilated world body (`base * scale * scale`)
/// so parabolic arcs match real-time trajectories traversed at `time_scale`.
pub fn gravity_scale_for_time_dilation(base_grav_scale: f32, time_scale: f32) -> f32 {
    if !base_grav_scale.is_finite() {
        return 0.0;
    }
    let s = sanitize_time_scale(time_scale);
    base_grav_scale * s * s
}

#[inline]
fn vec3_is_finite(v: [f32; 3]) -> bool {
    v[0].is_finite() && v[1].is_finite() && v[2].is_finite()
}

#[inline]
fn vec3_len_sq(v: [f32; 3]) -> f32 {
    v[0] * v[0] + v[1] * v[1] + v[2] * v[2]
}

#[inline]
fn vec3_add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queue_accumulates_same_target_and_counts_hits() {
        let mut q = DeferredTimeStopQueue::new();
        assert!(q.is_empty());
        assert_eq!(q.total_hit_count(), 0);
        assert_eq!(q.prop_target_count(), 0);
        assert_eq!(q.npc_target_count(), 0);

        q.record_prop_impulse(101, [10.0, 2.0, 0.0], [1.0, 0.0, 0.0]);
        q.record_prop_impulse(101, [5.0, 3.0, -2.0], [0.5, 1.0, 0.0]);
        q.record_prop_impulse(202, [0.0, 8.0, 0.0], [0.0, 2.0, 0.0]);

        q.record_npc_hit(7, [4.0, 3.0, 0.0]);
        q.record_npc_hit(7, [6.0, 2.0, -1.0]);
        q.record_npc_hit(9, [-3.0, 5.0, 2.0]);

        assert!(!q.is_empty());
        assert_eq!(q.prop_target_count(), 2);
        assert_eq!(q.npc_target_count(), 2);
        assert_eq!(q.total_hit_count(), 6);

        let props: Vec<_> = q.drain_props().collect();
        assert_eq!(props.len(), 2);
        assert_eq!(props[0].prop_rid_id, 101);
        assert_eq!(props[0].hit_count, 2);
        assert!((props[0].linear_impulse[0] - 15.0).abs() < 1e-4);
        assert!((props[0].linear_impulse[1] - 5.0).abs() < 1e-4);
        assert!((props[0].linear_impulse[2] + 2.0).abs() < 1e-4);
        assert!((props[0].torque_impulse[0] - 1.5).abs() < 1e-4);
        assert!((props[0].torque_impulse[1] - 1.0).abs() < 1e-4);

        let npcs: Vec<_> = q.drain_npcs().collect();
        assert_eq!(npcs.len(), 2);
        assert_eq!(npcs[0].npc_id, 7);
        assert_eq!(npcs[0].hit_count, 2);
        assert!((npcs[0].launch_vel[0] - 10.0).abs() < 1e-4);
        assert!((npcs[0].launch_vel[1] - 5.0).abs() < 1e-4);
        assert!((npcs[0].launch_vel[2] + 1.0).abs() < 1e-4);

        assert!(q.is_empty());
        assert_eq!(q.total_hit_count(), 0);
    }

    #[test]
    fn queue_clamps_extreme_accumulations_and_ignores_nan_or_zero() {
        let mut q = DeferredTimeStopQueue::new();

        // NaN and zero hits are safely ignored.
        q.record_prop_impulse(1, [f32::NAN, 1.0, 0.0], [f32::INFINITY, 0.0, 0.0]);
        q.record_prop_impulse(2, [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]);
        q.record_npc_hit(3, [f32::NAN, 0.0, 0.0]);
        q.record_npc_hit(4, [0.0, 0.0, 0.0]);
        assert!(q.is_empty());

        // Extreme stacked hits clamp strictly to canonical maxima.
        for _ in 0..20 {
            q.record_prop_impulse(55, [80.0, 40.0, 0.0], [10.0, 12.0, 0.0]);
            q.record_npc_hit(88, [12.0, 8.0, 0.0]);
        }
        let prop = q.props()[0];
        let prop_lin_mag = vec3_len_sq(prop.linear_impulse).sqrt();
        let prop_torq_mag = vec3_len_sq(prop.torque_impulse).sqrt();
        assert!(
            prop_lin_mag <= DEFERRED_PROP_MAX_LINEAR_IMPULSE_NS + 1e-3,
            "prop linear impulse exceeded cap: {prop_lin_mag}"
        );
        assert!(
            prop_torq_mag <= DEFERRED_PROP_MAX_TORQUE_IMPULSE_NMS + 1e-3,
            "prop torque impulse exceeded cap: {prop_torq_mag}"
        );
        assert_eq!(prop.hit_count, 20);

        let npc = q.npcs()[0];
        let npc_speed = vec3_len_sq(npc.launch_vel).sqrt();
        assert!(
            npc_speed <= DEFERRED_NPC_MAX_LAUNCH_SPEED_MPS + 1e-3,
            "npc launch speed exceeded cap: {npc_speed}"
        );
        assert_eq!(npc.hit_count, 20);
    }

    #[test]
    fn queue_retains_backing_capacity_across_drain_and_clear() {
        let mut q = DeferredTimeStopQueue::new();
        let initial_prop_cap = q.props.capacity();
        let initial_npc_cap = q.npcs.capacity();
        assert!(initial_prop_cap >= INITIAL_PROP_QUEUE_CAP);
        assert!(initial_npc_cap >= INITIAL_NPC_QUEUE_CAP);

        for i in 0..20_u64 {
            q.record_prop_impulse(i + 1, [3.0, 2.0, 0.0], [0.5, 0.0, 0.0]);
            q.record_npc_hit(i + 1, [5.0, 4.0, 0.0]);
        }
        assert_eq!(q.props.capacity(), initial_prop_cap);
        assert_eq!(q.npcs.capacity(), initial_npc_cap);

        assert_eq!(q.drain_props().count(), 20);
        assert_eq!(q.drain_npcs().count(), 20);
        assert!(q.is_empty());
        assert_eq!(q.props.capacity(), initial_prop_cap);
        assert_eq!(q.npcs.capacity(), initial_npc_cap);

        q.record_prop_impulse(99, [4.0, 1.0, 0.0], [0.0; 3]);
        q.clear();
        assert!(q.is_empty());
        assert_eq!(q.props.capacity(), initial_prop_cap);
        assert_eq!(q.npcs.capacity(), initial_npc_cap);
    }

    #[test]
    fn remote_prop_impulse_sets_and_preserves_from_remote_flag() {
        let mut q = DeferredTimeStopQueue::new();
        q.record_prop_impulse(10, [4.0, 1.0, 0.0], [0.0; 3]);
        assert!(!q.props()[0].from_remote);

        q.record_remote_prop_impulse(10, [3.0, 2.0, 0.0], [0.5, 0.0, 0.0]);
        assert!(q.props()[0].from_remote);
        assert_eq!(q.props()[0].hit_count, 2);

        q.record_prop_impulse(10, [1.0, 0.0, 0.0], [0.0; 3]);
        assert!(
            q.props()[0].from_remote,
            "subsequent local hit must not clear remote suppression flag"
        );
    }

    #[test]
    fn slow_mo_velocity_and_gravity_preserve_ballistic_trajectory() {
        let v0 = [12.0_f32, 9.0, -4.5];
        let slow_scale = 0.22_f32;
        let v_slow = scale_velocity_for_time_dilation(v0, 1.0, slow_scale);
        assert!((v_slow[0] - v0[0] * slow_scale).abs() < 1e-4);
        assert!((v_slow[1] - v0[1] * slow_scale).abs() < 1e-4);
        assert!((v_slow[2] - v0[2] * slow_scale).abs() < 1e-4);

        // Round-trip 1.0 -> 0.22 -> 1.0 restores exact original velocity.
        let v_back = scale_velocity_for_time_dilation(v_slow, slow_scale, 1.0);
        for axis in 0..3 {
            assert!((v_back[axis] - v0[axis]).abs() < 1e-4);
        }

        // Identity scale returns input unchanged; NaN sanitizes to zero.
        assert_eq!(scale_velocity_for_time_dilation(v0, 0.5, 0.5), v0);
        assert_eq!(
            scale_velocity_for_time_dilation([f32::NAN, 1.0, 2.0], 1.0, 0.22),
            [0.0; 3]
        );

        // Gravity scales quadratically (base * s^2) so apex height v_y^2 / (2*g) is invariant!
        let base_g = 9.8_f32;
        let g_scale_slow = gravity_scale_for_time_dilation(1.0, slow_scale);
        assert!((g_scale_slow - slow_scale * slow_scale).abs() < 1e-6);
        let apex_normal = (v0[1] * v0[1]) / (2.0 * base_g);
        let apex_slow = (v_slow[1] * v_slow[1]) / (2.0 * base_g * g_scale_slow);
        assert!(
            (apex_normal - apex_slow).abs() < 1e-4,
            "ballistic apex drifted under slow-mo: normal={apex_normal} slow={apex_slow}"
        );

        // Floaty prop base gravity scale (e.g. beach ball 0.55) scales proportionally.
        let beach_slow = gravity_scale_for_time_dilation(0.55, 0.25);
        assert!((beach_slow - 0.55 * 0.0625).abs() < 1e-6);
        assert_eq!(gravity_scale_for_time_dilation(f32::NAN, 0.25), 0.0);
    }

    #[test]
    fn time_control_mode_helpers_behave_canonically() {
        assert!(!TimeControlMode::Normal.is_frozen());
        assert!(!TimeControlMode::Normal.is_slow_mo());
        assert!((TimeControlMode::Normal.time_scale() - 1.0).abs() < 1e-6);

        let slow = TimeControlMode::SlowMo { scale: 0.22 };
        assert!(!slow.is_frozen());
        assert!(slow.is_slow_mo());
        assert!((slow.time_scale() - 0.22).abs() < 1e-6);

        let clamped_slow = TimeControlMode::SlowMo { scale: 0.0 };
        assert!((clamped_slow.time_scale() - TIME_SCALE_MIN).abs() < 1e-6);

        assert!(TimeControlMode::Frozen.is_frozen());
        assert!(!TimeControlMode::Frozen.is_slow_mo());
        assert_eq!(TimeControlMode::Frozen.time_scale(), 0.0);
    }

    #[test]
    fn combine_world_time_scales_picks_slower_and_preserves_freeze() {
        assert!((combine_world_time_scales(1.0, 1.0) - 1.0).abs() < 1e-6);
        assert!((combine_world_time_scales(1.0, 0.18) - 0.18).abs() < 1e-6);
        assert!((combine_world_time_scales(0.22, 1.0) - 0.22).abs() < 1e-6);
        assert!((combine_world_time_scales(0.22, 0.18) - 0.18).abs() < 1e-6);
        assert!((combine_world_time_scales(0.10, 0.18) - 0.10).abs() < 1e-6);
        assert_eq!(combine_world_time_scales(0.0, 0.18), 0.0);
        assert_eq!(combine_world_time_scales(1.0, 0.0), 0.0);
        assert_eq!(combine_world_time_scales(0.0, 0.0), 0.0);
        assert!((combine_world_time_scales(f32::NAN, 0.5) - 0.5).abs() < 1e-6);
        assert!((combine_world_time_scales(0.4, f32::INFINITY) - 0.4).abs() < 1e-6);
        assert!((combine_world_time_scales(1.0, 0.01) - TIME_SCALE_MIN).abs() < 1e-6);
    }
}
