//! The event bus and the activity log live in the foundation crate (#854); this
//! hands them on as `crate::events`, beside the one piece that has to stay in
//! the core: `Subscription`, the handle `Core::subscribe` gives a shell, which
//! uniffi exports from the crate that holds `Core`.

use std::sync::{Arc, Mutex};

pub use anibeam_foundation::events::*;

use crate::contract::EventListener;
use crate::sync::recover;

/// Handed back by `Core::subscribe`; dropping it or calling `unsubscribe`
/// removes the listener. It holds the foundation's `Listening`, which does
/// the removing, once.
#[derive(uniffi::Object)]
pub struct Subscription {
    listening: Mutex<Option<Listening>>,
}

impl Subscription {
    pub fn new(bus: Arc<EventBus>, listener: Arc<dyn EventListener>) -> Arc<Subscription> {
        Arc::new(Subscription {
            listening: Mutex::new(Some(Listening::new(bus, listener))),
        })
    }
}

#[uniffi::export]
impl Subscription {
    pub fn unsubscribe(&self) {
        // Taken out of the mutex before it is dropped: the drop takes the
        // bus's own lock.
        let listening = recover(&self.listening).take();
        drop(listening);
    }
}
