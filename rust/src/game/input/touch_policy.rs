//! Pure Rust mobile platform capabilities, touch-controls visibility policy, Bluetooth/USB
//! controller hotplug tracking, main-input device switching, and connect/disconnect notices
//! (Godot-free).

use crate::game::input::actions::{
    ControllerFamily, InputDeviceKind, detect_controller_family,
};

/// Maximum simultaneously tracked hardware/simulated controllers (zero-alloc fixed table).
pub const MAX_TRACKED_CONTROLLERS: usize = 8;

/// User preference controlling when on-screen mobile touch controls are visible during gameplay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TouchControlsMode {
    /// Show on Android/iOS (or touch-active devices) when Touch is the active main input and no
    /// hardware/Bluetooth controller is connected; auto-hide on controller connect and restore on
    /// last controller disconnect.
    #[default]
    Auto,
    /// Always show on-screen touch controls during gameplay (modals still hide them).
    AlwaysOn,
    /// Never show on-screen touch controls.
    Off,
}

impl TouchControlsMode {
    pub const ALL: [TouchControlsMode; 3] = [Self::Auto, Self::AlwaysOn, Self::Off];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::AlwaysOn => "always_on",
            Self::Off => "off",
        }
    }

    pub fn from_id(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "always_on" | "alwayson" | "on" => Some(Self::AlwaysOn),
            "off" | "disabled" => Some(Self::Off),
            _ => None,
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::AlwaysOn => "Always On",
            Self::Off => "Off",
        }
    }

    /// Cycle through modes by `dir` (`-1` or `+1`) with wrap-around.
    pub const fn step(self, dir: i8) -> Self {
        let idx = match self {
            Self::Auto => 0usize,
            Self::AlwaysOn => 1usize,
            Self::Off => 2usize,
        };
        let next = if dir < 0 {
            (idx + Self::ALL.len() - 1) % Self::ALL.len()
        } else {
            (idx + 1) % Self::ALL.len()
        };
        Self::ALL[next]
    }
}

/// Detected or simulated platform input capabilities (Android/iOS vs desktop).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct PlatformInputCaps {
    /// True on Android or iOS mobile operating systems.
    pub is_mobile_os: bool,
    /// True when the platform exposes touchscreen input.
    pub has_touchscreen: bool,
}

impl PlatformInputCaps {
    pub const DESKTOP: Self = Self {
        is_mobile_os: false,
        has_touchscreen: false,
    };
    pub const MOBILE: Self = Self {
        is_mobile_os: true,
        has_touchscreen: true,
    };

    #[inline]
    pub const fn supports_touch(self) -> bool {
        self.is_mobile_os || self.has_touchscreen
    }
}

/// One-shot controller connect/disconnect status notice drained by the app for HUD toasts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputNotice {
    ControllerConnected {
        controller_name: String,
        family: ControllerFamily,
        touch_controls_hidden: bool,
    },
    ControllerDisconnected {
        previous_name: String,
        touch_controls_restored: bool,
    },
}

impl InputNotice {
    pub const fn title(&self) -> &'static str {
        match self {
            Self::ControllerConnected { .. } => "CONTROLLER CONNECTED",
            Self::ControllerDisconnected { .. } => "CONTROLLER DISCONNECTED",
        }
    }

    pub fn subtitle(&self) -> String {
        match self {
            Self::ControllerConnected {
                controller_name,
                family,
                touch_controls_hidden,
            } => {
                let label = if controller_name.trim().is_empty() {
                    format!("{} Controller", family.display_name())
                } else {
                    controller_name.clone()
                };
                if *touch_controls_hidden {
                    format!("{label} • Touch controls off")
                } else {
                    label
                }
            }
            Self::ControllerDisconnected {
                previous_name,
                touch_controls_restored,
            } => {
                let label = if previous_name.trim().is_empty() {
                    "Controller disconnected".to_string()
                } else {
                    format!("{previous_name} disconnected")
                };
                if *touch_controls_restored {
                    format!("{label} • Touch controls on")
                } else {
                    label
                }
            }
        }
    }
}

/// Evaluate whether on-screen touch controls should be shown during gameplay (ignoring modals).
#[inline]
pub const fn should_show_touch_controls(
    mode: TouchControlsMode,
    active_device: InputDeviceKind,
    has_connected_controller: bool,
) -> bool {
    match mode {
        TouchControlsMode::Off => false,
        TouchControlsMode::AlwaysOn => true,
        TouchControlsMode::Auto => {
            !has_connected_controller && matches!(active_device, InputDeviceKind::Touch)
        }
    }
}

/// Choose the startup `InputDeviceKind` for the given platform, mode, and connected controllers.
#[inline]
pub const fn initial_active_device(
    mode: TouchControlsMode,
    caps: PlatformInputCaps,
    has_connected_controller: bool,
) -> InputDeviceKind {
    if has_connected_controller {
        return InputDeviceKind::Gamepad;
    }
    match mode {
        TouchControlsMode::AlwaysOn => InputDeviceKind::Touch,
        TouchControlsMode::Auto if caps.is_mobile_os => InputDeviceKind::Touch,
        TouchControlsMode::Auto | TouchControlsMode::Off => InputDeviceKind::KeyboardMouse,
    }
}

/// Choose the fallback `InputDeviceKind` when the last connected controller disconnects.
/// On mobile OS (Android/iOS) or `AlwaysOn`, returns to `Touch`; on desktop (even touchscreen
/// laptops), returns to `KeyboardMouse` so unplugging a USB pad does not unexpectedly pop up
/// mobile controls.
#[inline]
pub const fn fallback_device_after_disconnect(
    mode: TouchControlsMode,
    caps: PlatformInputCaps,
) -> InputDeviceKind {
    match mode {
        TouchControlsMode::AlwaysOn => InputDeviceKind::Touch,
        TouchControlsMode::Auto if caps.is_mobile_os => InputDeviceKind::Touch,
        TouchControlsMode::Auto | TouchControlsMode::Off => InputDeviceKind::KeyboardMouse,
    }
}

/// Tracked connected controller slot.
#[derive(Debug, Clone, PartialEq, Eq)]
struct TrackedPad {
    device_id: i32,
    name: String,
    family: ControllerFamily,
    simulated: bool,
}

/// Outcome returned when updating controller connection state so the bridge knows whether to
/// flush latched gamepad inputs and/or touch inputs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ConnectionTransition {
    pub clear_gamepad_state: bool,
    pub clear_touch_state: bool,
}

/// Pure Rust session state for active device switching, mobile/touch visibility, and
/// multi-controller Bluetooth/USB hotplug management.
#[derive(Debug, Clone)]
pub struct DeviceSessionState {
    caps: PlatformInputCaps,
    active_device: InputDeviceKind,
    detected_family: ControllerFamily,
    connected_controller_name: String,
    active_joy_device: Option<i32>,
    active_joy_from_hardware: bool,
    tracked_pads: [Option<TrackedPad>; MAX_TRACKED_CONTROLLERS],
    device_revision: u64,
    pending_notice: Option<InputNotice>,
}

impl DeviceSessionState {
    pub fn new(caps: PlatformInputCaps, mode: TouchControlsMode) -> Self {
        let active_device = initial_active_device(mode, caps, false);
        Self {
            caps,
            active_device,
            detected_family: ControllerFamily::Xbox,
            connected_controller_name: String::new(),
            active_joy_device: None,
            active_joy_from_hardware: false,
            tracked_pads: std::array::from_fn(|_| None),
            device_revision: 1,
            pending_notice: None,
        }
    }

    #[inline]
    pub const fn platform_caps(&self) -> PlatformInputCaps {
        self.caps
    }

    #[inline]
    pub const fn active_device(&self) -> InputDeviceKind {
        self.active_device
    }

    #[inline]
    pub const fn detected_family(&self) -> ControllerFamily {
        self.detected_family
    }

    #[inline]
    pub fn connected_controller_name(&self) -> &str {
        &self.connected_controller_name
    }

    #[inline]
    pub const fn active_joy_device(&self) -> Option<i32> {
        self.active_joy_device
    }

    #[inline]
    pub const fn device_revision(&self) -> u64 {
        self.device_revision
    }

    /// Count of currently connected hardware or simulated Bluetooth/USB controllers.
    pub fn connected_controller_count(&self) -> usize {
        self.tracked_pads.iter().filter(|slot| slot.is_some()).count()
    }

    /// True if at least one hardware/simulated controller is connected, or if a synthetic
    /// headless gamepad device is active.
    #[inline]
    pub fn has_connected_controller(&self) -> bool {
        self.connected_controller_count() > 0 || self.active_joy_device.is_some()
    }

    /// True if at least one real or simulated connected controller is present.
    #[inline]
    pub fn has_hardware_or_simulated_controller(&self) -> bool {
        self.connected_controller_count() > 0
    }

    /// True when on-screen gameplay touch controls should currently be visible (modal-independent).
    #[inline]
    pub fn should_show_touch_controls(&self, mode: TouchControlsMode) -> bool {
        should_show_touch_controls(
            mode,
            self.active_device,
            self.has_hardware_or_simulated_controller(),
        )
    }

    pub fn take_pending_notice(&mut self) -> Option<InputNotice> {
        self.pending_notice.take()
    }

    pub fn bump_revision(&mut self) {
        self.device_revision = self.device_revision.wrapping_add(1);
    }

    /// Switch active device directly to `KeyboardMouse` (ignores emulated touch-mouse upstream).
    pub fn notify_kbm_activity(&mut self) -> bool {
        self.set_active_device(InputDeviceKind::KeyboardMouse)
    }

    /// Record activity from a gamepad button or axis event (works for both real and synthetic
    /// headless joypad events).
    pub fn notify_gamepad_activity(&mut self, device_id: i32, name: &str) -> bool {
        let mut changed = false;
        if self.active_joy_device != Some(device_id) {
            self.active_joy_device = Some(device_id);
            let tracked_info = self
                .find_tracked(device_id)
                .map(|p| (p.family, p.name.clone()));
            match tracked_info {
                Some((family, tracked_name)) => {
                    self.active_joy_from_hardware = true;
                    self.detected_family = family;
                    self.connected_controller_name = tracked_name;
                }
                None => {
                    self.active_joy_from_hardware = false;
                    self.detected_family = detect_controller_family(name);
                    self.connected_controller_name.clear();
                    self.connected_controller_name.push_str(name);
                }
            }
            self.bump_revision();
            changed = true;
        }
        if self.set_active_device(InputDeviceKind::Gamepad) {
            changed = true;
        }
        changed
    }

    /// Record real screen touch activity. While a hardware/Bluetooth controller is connected in
    /// `Auto` mode, touch taps do NOT switch away from Gamepad or pop touch controls back up.
    pub fn notify_touch_activity(&mut self, mode: TouchControlsMode) -> bool {
        match mode {
            TouchControlsMode::Off => false,
            TouchControlsMode::AlwaysOn => self.set_active_device(InputDeviceKind::Touch),
            TouchControlsMode::Auto => {
                if self.has_hardware_or_simulated_controller() {
                    return false;
                }
                self.set_active_device(InputDeviceKind::Touch)
            }
        }
    }

    /// Re-evaluate active device when the user changes `TouchControlsMode`.
    pub fn on_touch_controls_mode_changed(&mut self, mode: TouchControlsMode) -> ConnectionTransition {
        let mut transition = ConnectionTransition::default();
        let has_hw = self.has_hardware_or_simulated_controller();
        match mode {
            TouchControlsMode::Off => {
                transition.clear_touch_state = true;
                if self.active_device == InputDeviceKind::Touch {
                    let next = if has_hw {
                        InputDeviceKind::Gamepad
                    } else {
                        InputDeviceKind::KeyboardMouse
                    };
                    if !self.set_active_device(next) {
                        self.bump_revision();
                    }
                } else {
                    self.bump_revision();
                }
            }
            TouchControlsMode::AlwaysOn => {
                if !has_hw {
                    if !self.set_active_device(InputDeviceKind::Touch) {
                        self.bump_revision();
                    }
                } else {
                    self.bump_revision();
                }
            }
            TouchControlsMode::Auto => {
                if has_hw {
                    transition.clear_touch_state = true;
                    if self.active_device == InputDeviceKind::Touch {
                        self.set_active_device(InputDeviceKind::Gamepad);
                    } else {
                        self.bump_revision();
                    }
                } else if self.caps.is_mobile_os {
                    if !self.set_active_device(InputDeviceKind::Touch) {
                        self.bump_revision();
                    }
                } else {
                    self.bump_revision();
                }
            }
        }
        transition
    }

    /// Override platform capabilities (used for Android/iOS simulation in headless tests).
    pub fn set_platform_caps(
        &mut self,
        caps: PlatformInputCaps,
        mode: TouchControlsMode,
    ) -> ConnectionTransition {
        self.caps = caps;
        let has_hw = self.has_hardware_or_simulated_controller();
        let next = initial_active_device(mode, caps, has_hw);
        self.active_device = next;
        self.bump_revision();
        ConnectionTransition {
            clear_gamepad_state: false,
            clear_touch_state: !self.should_show_touch_controls(mode),
        }
    }

    /// Handle hardware or simulated Bluetooth/USB controller connect.
    pub fn on_controller_connected(
        &mut self,
        device_id: i32,
        name: &str,
        simulated: bool,
        mode: TouchControlsMode,
        emit_notice: bool,
    ) -> ConnectionTransition {
        let was_showing_touch = self.should_show_touch_controls(mode);
        let family = detect_controller_family(name);
        let already_present = self.upsert_tracked_pad(TrackedPad {
            device_id,
            name: name.to_string(),
            family,
            simulated,
        });

        self.active_joy_device = Some(device_id);
        self.active_joy_from_hardware = true;
        self.detected_family = family;
        self.connected_controller_name.clear();
        self.connected_controller_name.push_str(name);
        self.active_device = InputDeviceKind::Gamepad;
        self.bump_revision();

        let now_showing_touch = self.should_show_touch_controls(mode);
        let touch_controls_hidden = was_showing_touch && !now_showing_touch;

        if emit_notice && !already_present {
            self.pending_notice = Some(InputNotice::ControllerConnected {
                controller_name: name.to_string(),
                family,
                touch_controls_hidden,
            });
        }

        ConnectionTransition {
            clear_gamepad_state: false,
            clear_touch_state: touch_controls_hidden || !now_showing_touch,
        }
    }

    /// Handle hardware or simulated Bluetooth/USB controller disconnect.
    /// Always clears stuck gamepad inputs; promotes another connected controller if one exists,
    /// otherwise falls back to Touch (on mobile) or KeyboardMouse (on desktop).
    pub fn on_controller_disconnected(
        &mut self,
        device_id: i32,
        mode: TouchControlsMode,
        emit_notice: bool,
    ) -> ConnectionTransition {
        let was_showing_touch = self.should_show_touch_controls(mode);
        let removed = self.remove_tracked_pad(device_id);
        let was_active = self.active_joy_device == Some(device_id);

        if removed.is_none() && !was_active {
            return ConnectionTransition::default();
        }

        let previous_name = removed
            .map(|p| p.name)
            .unwrap_or_else(|| self.connected_controller_name.clone());

        if let Some(next_pad) = self.first_tracked_pad().cloned() {
            // Another controller is still connected: seamlessly fail over without dropping Gamepad.
            self.active_joy_device = Some(next_pad.device_id);
            self.active_joy_from_hardware = true;
            self.detected_family = next_pad.family;
            self.connected_controller_name.clear();
            self.connected_controller_name.push_str(&next_pad.name);
            self.bump_revision();
            return ConnectionTransition {
                clear_gamepad_state: true,
                clear_touch_state: false,
            };
        }

        // Last controller disconnected: clear active joypad and fall back cleanly.
        self.active_joy_device = None;
        self.active_joy_from_hardware = false;
        self.connected_controller_name.clear();
        self.detected_family = ControllerFamily::Xbox;
        self.active_device = fallback_device_after_disconnect(mode, self.caps);
        self.bump_revision();

        let now_showing_touch = self.should_show_touch_controls(mode);
        let touch_controls_restored = !was_showing_touch && now_showing_touch;

        if emit_notice {
            self.pending_notice = Some(InputNotice::ControllerDisconnected {
                previous_name,
                touch_controls_restored,
            });
        }

        ConnectionTransition {
            clear_gamepad_state: true,
            clear_touch_state: false,
        }
    }

    /// Reconcile non-simulated hardware joypad list from periodic Godot polling fallback.
    /// Preserves simulated controllers and non-hardware synthetic test joypad events.
    pub fn reconcile_hardware_pads(
        &mut self,
        live_pads: &[(i32, String)],
        mode: TouchControlsMode,
        emit_notice: bool,
    ) -> ConnectionTransition {
        let mut transition = ConnectionTransition::default();

        // Remove any previously tracked hardware (non-simulated) pad no longer in `live_pads`.
        let mut removed_ids = [None::<i32>; MAX_TRACKED_CONTROLLERS];
        let mut removed_count = 0usize;
        for pad in self.tracked_pads.iter().flatten() {
            if !pad.simulated && !live_pads.iter().any(|(id, _)| *id == pad.device_id) {
                removed_ids[removed_count] = Some(pad.device_id);
                removed_count += 1;
            }
        }
        for id in removed_ids.into_iter().take(removed_count).flatten() {
            let t = self.on_controller_disconnected(id, mode, emit_notice);
            transition.clear_gamepad_state |= t.clear_gamepad_state;
            transition.clear_touch_state |= t.clear_touch_state;
        }

        // Add any newly discovered hardware pads.
        for (id, name) in live_pads {
            if self.find_tracked(*id).is_none() {
                let t = self.on_controller_connected(*id, name, false, mode, emit_notice);
                transition.clear_gamepad_state |= t.clear_gamepad_state;
                transition.clear_touch_state |= t.clear_touch_state;
            }
        }

        // If hardware list is empty and no tracked pads remain, drop stale hardware active_joy.
        if live_pads.is_empty()
            && self.connected_controller_count() == 0
            && self.active_joy_device.is_some()
            && self.active_joy_from_hardware
        {
            if let Some(id) = self.active_joy_device {
                let t = self.on_controller_disconnected(id, mode, emit_notice);
                transition.clear_gamepad_state |= t.clear_gamepad_state;
                transition.clear_touch_state |= t.clear_touch_state;
            }
        }

        transition
    }

    /// Remove all simulated controllers (used by test reset/teardown).
    pub fn clear_simulated_controllers(&mut self, mode: TouchControlsMode) -> ConnectionTransition {
        let mut sim_ids = [None::<i32>; MAX_TRACKED_CONTROLLERS];
        let mut count = 0usize;
        for pad in self.tracked_pads.iter().flatten() {
            if pad.simulated {
                sim_ids[count] = Some(pad.device_id);
                count += 1;
            }
        }
        let mut transition = ConnectionTransition::default();
        for id in sim_ids.into_iter().take(count).flatten() {
            let t = self.on_controller_disconnected(id, mode, false);
            transition.clear_gamepad_state |= t.clear_gamepad_state;
            transition.clear_touch_state |= t.clear_touch_state;
        }
        self.pending_notice = None;
        transition
    }

    fn set_active_device(&mut self, kind: InputDeviceKind) -> bool {
        if self.active_device != kind {
            self.active_device = kind;
            self.bump_revision();
            true
        } else {
            false
        }
    }

    fn find_tracked(&self, device_id: i32) -> Option<&TrackedPad> {
        self.tracked_pads
            .iter()
            .flatten()
            .find(|p| p.device_id == device_id)
    }

    fn first_tracked_pad(&self) -> Option<&TrackedPad> {
        self.tracked_pads.iter().flatten().next()
    }

    /// Insert or update a tracked pad; returns `true` if `device_id` was already tracked.
    fn upsert_tracked_pad(&mut self, pad: TrackedPad) -> bool {
        for slot in &mut self.tracked_pads {
            if let Some(existing) = slot
                && existing.device_id == pad.device_id
            {
                *existing = pad;
                return true;
            }
        }
        for slot in &mut self.tracked_pads {
            if slot.is_none() {
                *slot = Some(pad);
                return false;
            }
        }
        // Table full: replace the last slot deterministically rather than dropping the newest pad.
        self.tracked_pads[MAX_TRACKED_CONTROLLERS - 1] = Some(pad);
        false
    }

    fn remove_tracked_pad(&mut self, device_id: i32) -> Option<TrackedPad> {
        for slot in &mut self.tracked_pads {
            if slot.as_ref().is_some_and(|p| p.device_id == device_id) {
                return slot.take();
            }
        }
        None
    }
}
