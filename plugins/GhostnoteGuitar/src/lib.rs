//! Ghostnote Guitar: a VST3 instrument that plays electric, acoustic and bass guitars.
//!
//! Nothing is sampled. Each string is a physical model ([`dsp::string`]) picked at a point along
//! its length, heard through magnetic pickups or a wooden body, then a tube amp, a cabinet and
//! effects. The same code also builds to WebAssembly for the demo on the website.

pub mod dsp;
pub mod params;
pub mod phrases;
pub mod ui;

use std::sync::OnceLock;

use ghostnote_kit::About;
use ghostnote_kit::ui::picker::Shelf;

use params::P;

pub static ABOUT: About = About {
    name: "Ghostnote Guitar",
    short: "Guitar",
    id: "ghostnote-guitar",
    version: env!("CARGO_PKG_VERSION"),
    class_id: [0x8E1B6A54, 0x3D0C4F7A, 0x9B52C1E6, 0x47A0D92F],
    magic: b"GNGUITAR",
    params: &params::PARAMS,
    // They belong to the song, not the sound.
    not_in_presets: &[P::Volume as usize, P::Tune as usize, P::Tuning as usize],
    built_in: include_str!("../presets/Ghostnote.gnpack"),
    category: |v| ["Electric", "Electric", "Hollow", "Acoustic", "Acoustic", "Acoustic", "Bass"][v.choice(P::Guitar)].to_string(),
    shelves: Some(&SHELVES),
    engine: |sample_rate| Box::new(dsp::engine::Engine::new(sample_rate)),
    view: dsp::engine::VIEW,
    face: || Box::new(ui::Guitar::default()),
    phrase: |group, name, _| phrases::phrase(group, name),
    bpm: phrases::BPM,
    beats: phrases::BEATS,
    sounds: OnceLock::new(),
};

/// Electric guitars fill the first shelves, basses the rest of the second one, acoustics the third.
const SHELVES: [Shelf; 3] = [
    Shelf { title: "Electric", groups: &["Electric", "Hollow"], row: 0, column: 0 },
    Shelf { title: "Bass", groups: &["Bass"], row: 1, column: 3 },
    Shelf { title: "Acoustic", groups: &["Acoustic"], row: 2, column: 0 },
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
