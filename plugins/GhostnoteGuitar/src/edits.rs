//! How the window changes parameters. Kept apart from the VST3 code so that the window also runs in
//! the browser demo, where there is no host.

use std::sync::Arc;

use crate::shared::Shared;

pub use slot::HandlerSlot;

/// A change takes effect at once and the host is told, so it can record automation and save it.
#[derive(Clone)]
pub struct Edits {
    pub shared: Arc<Shared>,
    pub handler: Arc<HandlerSlot>,
}

impl Edits {
    pub fn begin(&self, id: usize) {
        self.handler.begin(id as u32);
    }

    pub fn set(&self, id: usize, norm: f32) {
        self.shared.values.set(id, norm);
        self.handler.perform(id as u32, norm.clamp(0.0, 1.0) as f64);
    }

    pub fn end(&self, id: usize) {
        self.handler.end(id as u32);
    }

    pub fn once(&self, id: usize, norm: f32) {
        self.begin(id);
        self.set(id, norm);
        self.end(id);
    }
}

#[cfg(not(target_family = "wasm"))]
mod slot {
    use std::sync::Mutex;

    use vst3::ComPtr;
    use vst3::Steinberg::Vst::{IComponentHandler, IComponentHandlerTrait};

    /// The host's callback for parameter changes made in our window.
    #[derive(Default)]
    pub struct HandlerSlot(Mutex<Option<ComPtr<IComponentHandler>>>);

    // SAFETY: set and used on the host's GUI thread only, as VST3 requires; the mutex is there so
    // that even a host that breaks this rule can't tear the pointer.
    unsafe impl Send for HandlerSlot {}
    unsafe impl Sync for HandlerSlot {}

    impl HandlerSlot {
        pub fn get(&self) -> Option<ComPtr<IComponentHandler>> {
            self.0.lock().ok()?.clone()
        }

        pub fn set(&self, handler: Option<ComPtr<IComponentHandler>>) {
            if let Ok(mut slot) = self.0.lock() {
                *slot = handler;
            }
        }

        pub fn begin(&self, id: u32) {
            if let Some(h) = self.get() {
                unsafe { h.beginEdit(id) };
            }
        }

        pub fn perform(&self, id: u32, value: f64) {
            if let Some(h) = self.get() {
                unsafe { h.performEdit(id, value) };
            }
        }

        pub fn end(&self, id: u32) {
            if let Some(h) = self.get() {
                unsafe { h.endEdit(id) };
            }
        }
    }
}

/// A browser has no host to tell.
#[cfg(target_family = "wasm")]
mod slot {
    #[derive(Default)]
    pub struct HandlerSlot;

    impl HandlerSlot {
        pub fn begin(&self, _id: u32) {}
        pub fn perform(&self, _id: u32, _value: f64) {}
        pub fn end(&self, _id: u32) {}
    }
}
