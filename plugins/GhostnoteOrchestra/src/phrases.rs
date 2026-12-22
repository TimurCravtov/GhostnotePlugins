//! A short phrase that shows an instrument off, for the recordings and the browser demo.

use ghostnote_kit::Phrase;
use ghostnote_kit::params::Values;

use crate::dsp::model::{MODELS, Sound};
use crate::params::{ARTICULATION_NAMES, P};

pub const BPM: f32 = 100.0;
/// Every phrase starts its notes within this many beats, so it can be looped. The last ones may
/// ring a little longer.
pub const BEATS: f32 = 8.0;

/// Something in the middle of the instrument's range that suits how it is played.
pub fn phrase(v: &Values) -> Phrase {
    let m = &MODELS[v.choice(P::Instrument).min(MODELS.len() - 1)];
    let articulation = ARTICULATION_NAMES[v.choice(P::Articulation)];
    let mut out = Vec::new();
    let mut add = |t: f32, len: f32, v: f32, n: &[u8]| out.push((t, len, v, n.to_vec()));
    let (low, high) = (m.range.0 as i32, m.range.1 as i32);
    // The C nearest to a third of the way up.
    let root = ((low + (high - low) / 3 + 6) / 12 * 12).clamp(low, high - 12);
    let key = |step: i32| (root + step) as u8;
    let drum = matches!(&m.sound, Sound::Struck(s) if s.fixed.is_some());
    match articulation {
        "Swell" if drum => add(0.0, 5.0, 0.95, &[60]),
        "Tremolo" if drum => add(0.0, 4.0, 0.7, &[60]),
        _ if drum => {
            for (t, v) in [(0.0, 0.9), (3.0, 0.5), (4.0, 1.0)] {
                add(t, 1.0, v, &[60]);
            }
        }
        "Swell" => {
            add(0.0, 3.9, 0.95, &[key(0), key(7)]);
            add(4.0, 3.9, 1.0, &[key(-1).max(m.range.0), key(7)]);
        }
        "Short" | "Pizzicato" | "Accent" => {
            for (i, step) in [0, 0, 7, 0, 3, 0, 7, 8, 7, 3, 0, 3].into_iter().enumerate() {
                add(i as f32 * 0.5, 0.4, if i % 4 == 0 { 0.95 } else { 0.65 }, &[key(step)]);
            }
            add(6.0, 0.8, 1.0, &[key(0), key(7), key(12)]);
        }
        _ => {
            for (i, step) in [0, 4, 7].into_iter().enumerate() {
                add(i as f32 * 0.5, 0.52, 0.5 + 0.12 * i as f32, &[key(step)]);
            }
            add(1.5, 1.52, 0.9, &[key(12)]);
            add(3.0, 1.0, 0.7, &[key(9)]);
            add(4.0, 3.8, 0.7, &[key(0), key(4), key(7)]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phrases_fit_their_length_and_the_instrument() {
        for p in crate::ABOUT.sounds() {
            let v = crate::params::values();
            p.apply(&v);
            let range = MODELS[v.choice(P::Instrument)].range;
            let notes = phrase(&v);
            assert!(!notes.is_empty());
            for (at, len, v, n) in notes {
                assert!(at < BEATS && at + len <= BEATS + 2.0 && v <= 1.0 && !n.is_empty(), "{}", p.name);
                assert!(n.iter().all(|n| (range.0..=range.1).contains(n)), "{}: {n:?}", p.name);
            }
        }
    }
}
