//! Short phrases that show a preset off, for the recordings and the browser demo.

use ghostnote_kit::Phrase;
use ghostnote_kit::params::Values;

use crate::params::P;

pub const BPM: f32 = 140.0;
/// Every phrase starts its notes within this many beats, so it can be looped. The last ones may
/// ring a little longer.
pub const BEATS: f32 = 16.0;

/// What would be played with each kind of sound. The category may be a player's own; then the
/// settings tell what it is.
pub fn phrase(group: &str, preset: &str, v: &Values) -> Phrase {
    let mut out = Vec::new();
    let mut add = |t: f32, len: f32, v: f32, n: &[u8]| out.push((t, len, v, n.to_vec()));
    let arp = v.choice(P::ArpMode) != 0;
    match (group, preset) {
        _ if arp || group == "Arp" => {
            for (i, n) in [[45, 57, 60, 64], [41, 53, 57, 60], [48, 55, 60, 64], [43, 55, 59, 62]].iter().enumerate() {
                add(i as f32 * 4.0, 3.9, 0.8, n);
            }
        }
        ("Pad", _) => {
            for (i, n) in [[45, 60, 64, 71], [41, 60, 64, 69]].iter().enumerate() {
                add(i as f32 * 8.0, 7.6, 0.75, n);
            }
        }
        ("Keys", _) => {
            for (bar, n) in [[45, 60, 64, 67], [41, 60, 64, 69], [48, 59, 64, 67], [43, 59, 62, 69]].iter().enumerate() {
                let t = bar as f32 * 4.0;
                for (at, len, v) in [(0.0, 1.0, 0.85), (1.5, 0.4, 0.55), (2.5, 0.9, 0.7)] {
                    add(t + at, len, v, n);
                }
            }
        }
        ("Lead", _) => {
            let line = [(0.0, 1.4, 69), (1.5, 0.45, 72), (2.0, 1.9, 76), (4.0, 1.4, 74), (5.5, 0.45, 72), (6.0, 1.9, 69), (8.0, 1.4, 65), (9.5, 0.45, 69), (10.0, 1.9, 72), (12.0, 0.95, 71), (13.0, 0.95, 67), (14.0, 1.9, 69)];
            for (t, len, n) in line {
                add(t, len, 0.85, &[n]);
            }
        }
        ("Bass", _) => {
            for (bar, root) in [45, 45, 41, 43].into_iter().enumerate() {
                for (at, len, v, up) in [(0.0, 0.9, 0.95, 0), (1.5, 0.4, 0.7, 0), (2.0, 0.9, 0.85, 0), (3.0, 0.4, 0.75, 12), (3.5, 0.4, 0.7, 7)] {
                    add(bar as f32 * 4.0 + at, len, v, &[root + up]);
                }
            }
        }
        // Wobbles need long notes. Like the basses they sound an octave below the key.
        _ => {
            for (t, len, n) in [(0.0, 7.9, 41), (8.0, 3.9, 41), (12.0, 1.9, 44), (14.0, 1.9, 39)] {
                add(t, len, 0.9, &[n]);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phrases_fit_their_length() {
        for p in crate::ABOUT.sounds() {
            let values = crate::params::values();
            p.apply(&values);
            let notes = phrase(&p.group, &p.name, &values);
            assert!(!notes.is_empty());
            assert!(notes.iter().all(|(at, len, v, n)| *at < BEATS && at + len <= BEATS + 2.0 && *v <= 1.0 && !n.is_empty()), "{}", p.name);
        }
    }
}
