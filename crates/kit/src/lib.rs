//! What the Ghostnote plugins share: the VST3 side, the window with its controls and preset picker,
//! preset files, the browser demo and some effects.
//!
//! A plugin describes itself in one [`About`], brings an [`Engine`] that makes the sound and a
//! [`Face`](ui::Face) that lays out its window, and calls [`vst3!`] and [`web!`].

pub mod dsp;
pub mod edits;
pub mod params;
#[cfg(not(target_family = "wasm"))]
pub mod plugin;
pub mod presets;
#[cfg(test)]
mod sample;
pub mod shared;
pub mod ui;
pub mod web;

pub use ghostnote_presets;

use std::sync::OnceLock;

use params::{Param, Values};
use presets::Preset;

/// Everything that makes one plugin different from the next.
pub struct About {
    /// As hosts list it.
    pub name: &'static str,
    /// The name without "Ghostnote", for the window and the presets folder.
    pub short: &'static str,
    /// The name of the plugin in preset files. Never change it.
    pub id: &'static str,
    pub version: &'static str,
    /// Identifies the plugin in every host's saved projects. Never change it.
    pub class_id: [u32; 4],
    /// Starts the saved state. Never change it.
    pub magic: &'static [u8; 8],
    pub params: &'static [Param],
    /// Parameters that belong to the song, not the sound: presets neither set nor save them.
    pub not_in_presets: &'static [usize],
    /// The pack that comes with the plugin, a `.gnpack` file.
    pub built_in: &'static str,
    /// The category a saved sound gets.
    pub category: fn(&Values) -> String,
    /// Where the categories of the built-in pack go in the picker; `None` puts one below the other.
    pub shelves: Option<&'static [ui::picker::Shelf]>,
    pub engine: fn(f32) -> Box<dyn Engine>,
    /// How many numbers [`Engine::view`] writes.
    pub view: usize,
    pub face: fn() -> Box<dyn ui::Face>,
    /// Something to play that shows a preset off, by category and name. The name is empty for an
    /// edited sound.
    pub phrase: fn(&str, &str, &Values) -> Phrase,
    pub bpm: f32,
    /// Every phrase starts its notes within this many beats, so it can be looped.
    pub beats: f32,
    pub sounds: OnceLock<Vec<Preset>>,
}

/// `(beat, length in beats, velocity, notes)`
pub type Phrase = Vec<(f32, f32, f32, Vec<u8>)>;

/// The sound of a plugin.
pub trait Engine: Send {
    /// Adds nothing: `left` and `right` are overwritten. Must not allocate, lock or panic.
    fn process(&mut self, values: &Values, controllers: Controllers, time: Time, events: &[Event], left: &mut [f32], right: &mut [f32]);

    /// What the window shows of the sound.
    fn view(&self, out: &mut [f32]);
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Note {
    On { note: u8, velocity: f32 },
    Off { note: u8 },
    AllOff,
}

/// A note event `at` samples into the block.
#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub at: usize,
    pub note: Note,
}

/// Positions of the controllers a MIDI keyboard has.
#[derive(Clone, Copy, Default)]
pub struct Controllers {
    /// In semitones.
    pub bend: f32,
    pub wheel: f32,
    pub pedal: bool,
}

/// Where the song is.
#[derive(Clone, Copy, Debug)]
pub struct Time {
    pub tempo: f32,
    /// Quarter notes since the start of the song, while it plays.
    pub beat: Option<f64>,
}

impl Time {
    pub fn at_tempo(tempo: f32) -> Self {
        Self { tempo, beat: None }
    }
}

/// Exports the functions a host calls to load the plugin described by a `static` [`About`].
#[macro_export]
macro_rules! vst3 {
    ($about:path) => {
        #[cfg(target_os = "windows")]
        #[unsafe(no_mangle)]
        extern "system" fn InitDll() -> bool {
            true
        }

        #[cfg(target_os = "windows")]
        #[unsafe(no_mangle)]
        extern "system" fn ExitDll() -> bool {
            $crate::ui::window::unregister(&$about);
            true
        }

        #[cfg(target_os = "macos")]
        #[unsafe(no_mangle)]
        extern "system" fn bundleEntry(_bundle: *mut std::ffi::c_void) -> bool {
            true
        }

        #[cfg(target_os = "macos")]
        #[unsafe(no_mangle)]
        extern "system" fn bundleExit() -> bool {
            true
        }

        #[cfg(target_os = "linux")]
        #[unsafe(no_mangle)]
        extern "system" fn ModuleEntry(_library: *mut std::ffi::c_void) -> bool {
            true
        }

        #[cfg(target_os = "linux")]
        #[unsafe(no_mangle)]
        extern "system" fn ModuleExit() -> bool {
            true
        }

        #[cfg(not(target_family = "wasm"))]
        #[unsafe(no_mangle)]
        extern "system" fn GetPluginFactory() -> *mut std::ffi::c_void {
            $crate::plugin::factory(&$about)
        }
    };
}
