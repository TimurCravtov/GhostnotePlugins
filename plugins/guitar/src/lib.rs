//! Ghostnote Guitar: a VST3 instrument that plays electric, acoustic and bass guitars.
//!
//! Nothing is sampled. Each string is a physical model ([`dsp::string`]) picked at a point along
//! its length, heard through magnetic pickups or a wooden body, then a tube amp, a cabinet and
//! effects. The same code also builds to WebAssembly for the demo on the website (`web`).

pub mod dsp;
pub mod edits;
pub mod params;
pub mod phrases;
#[cfg(not(target_family = "wasm"))]
pub mod plugin;
pub mod presets;
pub mod shared;
pub mod ui;
#[cfg(target_family = "wasm")]
pub mod web;
