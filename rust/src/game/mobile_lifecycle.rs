//! Dedicated child `Node` capturing mobile OS lifecycle and Android Back notifications into
//! atomic flags so `FrizzyFoeGame` never overrides `INode3D::on_notification` (avoiding re-entrant
//! `Gd<T>::bind_mut()` panics during `ready()` / `exit_tree()` / `add_child()`).

use godot::classes::notify::NodeNotification;
use godot::classes::{INode, Node};
use godot::obj::{Base, NewAlloc};
use godot::prelude::{Gd, GodotClass, godot_api};
use std::sync::atomic::{AtomicU8, Ordering};

const FLAG_GO_BACK: u8 = 1 << 0;
const FLAG_APP_PAUSED: u8 = 1 << 1;
const FLAG_FOCUS_OUT: u8 = 1 << 2;

static PENDING_LIFECYCLE_FLAGS: AtomicU8 = AtomicU8::new(0);

/// Decoded snapshot of mobile lifecycle events drained since the last flush.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MobileLifecycleEvents {
    pub go_back_requested: bool,
    pub app_paused: bool,
    pub focus_out: bool,
}

impl MobileLifecycleEvents {
    /// Returns `true` when at least one lifecycle event flag is set.
    #[inline]
    pub const fn any(self) -> bool {
        self.go_back_requested || self.app_paused || self.focus_out
    }
}

/// Atomically drains and clears all pending OS lifecycle notification flags.
#[inline]
pub fn take_mobile_lifecycle_events() -> MobileLifecycleEvents {
    let bits = PENDING_LIFECYCLE_FLAGS.swap(0, Ordering::AcqRel);
    MobileLifecycleEvents {
        go_back_requested: (bits & FLAG_GO_BACK) != 0,
        app_paused: (bits & FLAG_APP_PAUSED) != 0,
        focus_out: (bits & FLAG_FOCUS_OUT) != 0,
    }
}

/// Lightweight child `Node` that records OS Back/Pause/Focus-Out notifications without touching
/// its parent's Rust borrow guard.
#[derive(GodotClass)]
#[class(base=Node)]
pub struct MobileLifecycleListener {
    base: Base<Node>,
}

#[godot_api]
impl INode for MobileLifecycleListener {
    fn init(base: Base<Node>) -> Self {
        Self { base }
    }

    fn on_notification(&mut self, what: NodeNotification) {
        let bit = match what {
            NodeNotification::WM_GO_BACK_REQUEST => FLAG_GO_BACK,
            NodeNotification::APPLICATION_PAUSED => FLAG_APP_PAUSED,
            NodeNotification::APPLICATION_FOCUS_OUT => FLAG_FOCUS_OUT,
            _ => return,
        };
        PENDING_LIFECYCLE_FLAGS.fetch_or(bit, Ordering::Release);
    }
}

/// Creates and attaches a [`MobileLifecycleListener`] child beneath `parent`.
pub fn mount_mobile_lifecycle_listener(parent: &mut Gd<Node>) -> Gd<MobileLifecycleListener> {
    PENDING_LIFECYCLE_FLAGS.store(0, Ordering::Release);
    let mut listener = MobileLifecycleListener::new_alloc();
    listener.set_name("MobileLifecycleListener");
    let child: Gd<Node> = listener.clone().upcast();
    parent.add_child(&child);
    listener
}
