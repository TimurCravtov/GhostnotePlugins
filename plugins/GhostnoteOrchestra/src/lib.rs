//! Ghostnote Orchestra: a VST3 instrument that plays the instruments of a symphony orchestra.
//!
//! Nothing is sampled. A sound is a bank of partials ([`dsp::voice`]) shaped by what is known about
//! the instrument ([`dsp::model`]): how its spectrum opens up when it is played louder, the
//! resonances of its body, bell or mouth, its breath or bow noise, and how its bars, skins and strings
//! ring. Sections are several players who don't quite agree. The same code also builds to WebAssembly
//! for the demo on the website.

pub mod dsp;
pub mod params;
pub mod phrases;
pub mod ui;

use std::sync::OnceLock;

use ghostnote_kit::About;
use ghostnote_kit::ui::picker::Shelf;

use dsp::model::MODELS;
use params::P;

pub static ABOUT: About = About {
    name: "Ghostnote Orchestra",
    short: "Orchestra",
    id: "ghostnote-orchestra",
    version: env!("CARGO_PKG_VERSION"),
    class_id: [0x5C0A3E71, 0xB7D44F29, 0xA16E8D03, 0x2F95C48B],
    magic: b"GNORCHES",
    params: &params::PARAMS,
    // They belong to the song, not the sound.
    not_in_presets: &[P::Volume as usize, P::Tune as usize, P::Keyswitches as usize],
    built_in: include_str!("../presets/Ghostnote.gnpack"),
    category: |v| format!("{:?}", MODELS[v.choice(P::Instrument)].family),
    shelves: Some(&SHELVES),
    engine: |sample_rate| Box::new(dsp::engine::Engine::new(sample_rate)),
    view: dsp::engine::VIEW,
    face: || Box::new(ui::Stage::default()),
    phrase: |_, _, values| phrases::phrase(values),
    bpm: phrases::BPM,
    beats: phrases::BEATS,
    sounds: OnceLock::new(),
};

const SHELVES: [Shelf; 6] = [
    Shelf { title: "Strings", groups: &["Strings"], column: 0 },
    Shelf { title: "Woodwinds", groups: &["Woodwinds"], column: 1 },
    Shelf { title: "Brass", groups: &["Brass"], column: 1 },
    Shelf { title: "Percussion", groups: &["Percussion"], column: 2 },
    Shelf { title: "Harp, keys & choir", groups: &["Keys"], column: 3 },
    Shelf { title: "Ensembles", groups: &["Ensembles"], column: 3 },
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

    #[test]
    fn a_saved_sound_gets_a_category_that_has_a_shelf() {
        for i in 0..MODELS.len() {
            let v = params::values();
            v.set_plain(P::Instrument, i as f32);
            assert!(SHELVES.iter().any(|s| s.groups.contains(&(ABOUT.category)(&v).as_str())), "{}", MODELS[i].name);
        }
    }
}
