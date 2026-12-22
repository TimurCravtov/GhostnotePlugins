//! Short phrases that show a preset off, for the recordings and the browser demo.

pub const BPM: f32 = 100.0;
/// Every phrase starts its notes within this many beats, so it can be looped. The last ones may
/// ring a little longer.
pub const BEATS: f32 = 8.0;

/// `(beat, length in beats, velocity, notes)`
pub type Phrase = Vec<(f32, f32, f32, Vec<u8>)>;

/// Something each kind of guitar would actually play. `preset` may be empty.
pub fn phrase(group: &str, preset: &str) -> Phrase {
    let mut out = Vec::new();
    let mut add = |t: f32, len: f32, v: f32, n: &[u8]| out.push((t, len, v, n.to_vec()));
    match (group, preset) {
        ("Bass", _) => {
            for (i, n) in [28, 28, 40, 31, 33, 33, 45, 35].iter().enumerate() {
                add(i as f32 * 0.5, 0.45, if i % 2 == 0 { 0.9 } else { 0.65 }, &[*n]);
            }
        }
        (_, "Metal Chug") => {
            for i in 0..12 {
                add(i as f32 * 0.25, 0.22, 0.4, &[40, 47]);
            }
            add(3.0, 0.9, 0.95, &[43, 50, 55]);
            add(4.0, 1.9, 0.95, &[40, 47, 52]);
        }
        (_, "Singing Lead") => {
            for (t, len, n) in [(0.0, 1.1, 64), (1.0, 0.6, 67), (1.5, 0.6, 69), (2.0, 2.0, 71), (4.0, 2.0, 76)] {
                add(t, len, 0.85, &[n]);
            }
        }
        (_, "Steel Fingerpicked" | "Nylon Classical") => {
            for (i, n) in [48, 60, 55, 64, 52, 60, 55, 64, 45, 57, 52, 60, 48, 60, 52, 64].iter().enumerate() {
                add(i as f32 * 0.5, 1.8, 0.6 + 0.2 * (i % 4 == 0) as u8 as f32, &[*n]);
            }
        }
        _ => {
            add(0.0, 1.4, 0.85, &[40, 47, 52, 55, 59, 64]);
            add(1.5, 0.45, 0.6, &[52, 55, 59, 64]);
            add(2.0, 1.9, 0.8, &[43, 47, 50, 55, 59, 67]);
            add(4.0, 1.4, 0.85, &[48, 52, 55, 60, 64]);
            add(5.5, 0.45, 0.6, &[55, 60, 64]);
            add(6.0, 1.9, 0.8, &[50, 57, 62, 66]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::PRESETS;

    #[test]
    fn phrases_fit_their_length() {
        for p in PRESETS.iter() {
            let notes = phrase(&p.group, &p.name);
            assert!(!notes.is_empty());
            assert!(notes.iter().all(|(at, len, v, n)| *at < BEATS && at + len <= BEATS + 2.0 && *v <= 1.0 && !n.is_empty()), "{}", p.name);
        }
    }
}
