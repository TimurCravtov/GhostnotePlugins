//! Ghostnote Synth: a VST3 wavetable synthesizer for dubstep and everything around it.
//!
//! Two oscillators read waves out of tables ([`dsp::tables`]), a filter that can also speak vowels
//! follows, and the wobble lane, two LFOs and two envelopes move all of it. Nothing is sampled.

pub mod dsp;
pub mod params;
pub mod phrases;
pub mod ui;

use std::sync::OnceLock;

use ghostnote_kit::About;
use ghostnote_kit::ui::picker::Shelf;

use params::P;

pub static ABOUT: About = About {
    name: "Ghostnote Synth",
    short: "Synth",
    id: "ghostnote-synth",
    version: env!("CARGO_PKG_VERSION"),
    class_id: [0x5D7E2C91, 0xB4A84E36, 0x8F1D60C3, 0x2A9E7B54],
    magic: b"GNSYNTH1",
    params: &params::PARAMS,
    not_in_presets: &[P::Volume as usize, P::Tune as usize],
    built_in: include_str!("../presets/Ghostnote.gnpack"),
    category: |_| "My sounds".to_string(),
    shelves: Some(&SHELVES),
    engine: |sample_rate| Box::new(dsp::engine::Synth::new(sample_rate)),
    view: dsp::engine::VIEW,
    face: || Box::new(ui::Orbs::default()),
    phrase: phrases::phrase,
    bpm: phrases::BPM,
    beats: phrases::BEATS,
    sounds: OnceLock::new(),
};

/// Seven sounds fit side by side.
const SHELVES: [Shelf; 6] = [
    Shelf { title: "Wobble", groups: &["Wobble"], row: 0, column: 0 },
    Shelf { title: "Bass", groups: &["Bass"], row: 1, column: 0 },
    Shelf { title: "Lead", groups: &["Lead"], row: 2, column: 0 },
    Shelf { title: "Keys", groups: &["Keys"], row: 2, column: 4 },
    Shelf { title: "Pad", groups: &["Pad"], row: 3, column: 0 },
    Shelf { title: "Arp", groups: &["Arp"], row: 3, column: 4 },
];

ghostnote_kit::vst3!(crate::ABOUT);
ghostnote_kit::web!(crate::ABOUT);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_presets_are_fine() {
        ghostnote_kit::presets::check(&ABOUT);
        for p in ABOUT.sounds() {
            assert!(SHELVES.iter().any(|s| s.groups.contains(&p.group.as_str())), "{}", p.name);
        }
    }
}
