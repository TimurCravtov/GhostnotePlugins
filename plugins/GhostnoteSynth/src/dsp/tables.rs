//! The wavetables: 16 sets of single waves that change from one end to the other. All of them are
//! calculated here when the plugin starts; there are no recordings.

use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

use ghostnote_kit::dsp::util::{Rng, lerp, soft};

/// Waves from one end of a table to the other.
pub const FRAMES: usize = 32;
/// Harmonics of the fullest version of a wave. Every next version has half as many, for higher notes.
const HARMONICS: usize = 512;
const LEVELS: usize = 10;
/// Points in the drawing of a wave.
pub const POINTS: usize = 256;

type Wave = fn(position: f32, phase: f32) -> f32;

pub const TABLES: [(&str, Wave); 16] = [
    ("Basics", basics),
    ("Growl", growl),
    ("Talk", talk),
    ("Metal", metal),
    ("Hollow", hollow),
    ("Teeth", teeth),
    ("Fold", fold),
    ("Pulse", pulse),
    ("Glass", glass),
    ("Organ", organ),
    ("Stairs", stairs),
    ("Scream", scream),
    ("Choir", choir),
    ("Strings", strings),
    ("Robot", robot),
    ("Shards", shards),
];

fn sin(x: f32) -> f32 {
    (TAU * x).sin()
}

fn saw(x: f32) -> f32 {
    2.0 * x.fract() - 1.0
}

fn basics(t: f32, x: f32) -> f32 {
    let tri = 1.0 - 4.0 * ((x + 0.25).fract() - 0.5).abs();
    let saw = saw(x + 0.5);
    let square = if x < 0.5 { 0.8 } else { -0.8 };
    match t * 3.0 {
        u if u < 1.0 => lerp(sin(x), tri, u),
        u if u < 2.0 => lerp(tri, saw, u - 1.0),
        u => lerp(saw, square, u - 2.0),
    }
}

/// A burst that rings at `pitch` times the note, once per cycle, like a voice does.
fn formant(x: f32, pitch: f32, decay: f32) -> f32 {
    sin(x * pitch) * (-x * decay).exp() * (1.0 - x).min(0.05) * 20.0
}

fn growl(t: f32, x: f32) -> f32 {
    let bite = 0.5 + 3.5 * (PI * t).sin();
    let body = sin(x + 0.16 * bite * sin(x * 2.0) + 0.05 * bite * sin(x * 5.0 + t));
    soft(1.6 * body + 1.1 * formant(x, lerp(3.0, 17.0, t), 5.0) + 0.5 * formant(x, lerp(22.0, 9.0, t), 7.0))
}

/// First and second formants of ah, eh, ee, oh, oo as multiples of a low note.
const VOWELS: [[f32; 3]; 5] = [[9.0, 14.0, 30.0], [6.5, 21.0, 31.0], [3.5, 27.0, 36.0], [5.5, 10.0, 29.0], [3.8, 7.5, 27.0]];

fn vowel(t: f32) -> [f32; 3] {
    let at = t * 3.999;
    let (i, f) = (at as usize, at.fract());
    std::array::from_fn(|k| lerp(VOWELS[i][k], VOWELS[i + 1][k], f))
}

fn talk(t: f32, x: f32) -> f32 {
    let [a, b, c] = vowel(t);
    0.35 * sin(x) + formant(x, a, 5.0) + 0.75 * formant(x, b, 7.0) + 0.4 * formant(x, c, 9.0)
}

fn metal(t: f32, x: f32) -> f32 {
    sin(x + (0.1 + 0.75 * t) * sin(x * 7.0) + 0.3 * t * sin(x * 11.0 + 0.2))
}

fn hollow(t: f32, x: f32) -> f32 {
    // Two saws, one moving away from the other: notches walk through the overtones.
    0.6 * (saw(x) - saw(x + 0.03 + 0.47 * t))
}

fn teeth(t: f32, x: f32) -> f32 {
    let r = 1.0 + 7.0 * t;
    saw(x * r + 0.5) * (1.0 - x).powf(0.6 * t.min(0.5) * 2.0)
}

fn fold(t: f32, x: f32) -> f32 {
    (PI * 0.5 * (1.0 + 7.0 * t) * sin(x) + 0.9 * t).sin()
}

fn pulse(t: f32, x: f32) -> f32 {
    let w = lerp(0.5, 0.03, t);
    if x < w { 1.0 - w } else { -w }
}

fn glass(t: f32, x: f32) -> f32 {
    let parts = [(1.0, 1.0, 0.0), (4.0, 0.7, 0.3), (9.0, 0.5, 0.55), (14.0, 0.4, 0.8), (23.0, 0.35, 1.0)];
    parts.iter().map(|(n, a, at)| a * sin(x * n) * (1.2 - 1.6 * (t - at).abs()).max(0.05)).sum()
}

fn organ(t: f32, x: f32) -> f32 {
    [1.0, 2.0, 3.0, 4.0, 6.0, 8.0, 12.0, 16.0]
        .iter()
        .enumerate()
        .map(|(i, n)| sin(x * n) * (t * 8.0 + 1.0 - i as f32).clamp(0.0, 1.0) * 0.55)
        .sum()
}

fn stairs(t: f32, x: f32) -> f32 {
    let steps = lerp(24.0, 1.4, t.sqrt());
    (sin(x) * steps).round() / steps
}

fn scream(t: f32, x: f32) -> f32 {
    let f = 5.0 + 38.0 * t * t;
    soft(1.4 * saw(x + 0.5) * 0.4 + 1.9 * formant(x, f, 3.0) + 0.9 * formant(x, f * 1.5, 4.0))
}

fn choir(t: f32, x: f32) -> f32 {
    let [a, b, c] = vowel(t);
    (1..48)
        .map(|n| {
            let h = n as f32;
            let near = |f: f32, w: f32| (-((h - f * 0.8) / w).powi(2)).exp();
            let level = 0.5 * near(1.0, 1.5) + near(a, 2.2) + 0.5 * near(b, 2.8) + 0.25 * near(c, 4.0);
            level * sin(x * h + h * h * 0.137)
        })
        .sum()
}

fn strings(t: f32, x: f32) -> f32 {
    (1..64)
        .map(|n| {
            let h = n as f32;
            let sway = 0.55 + 0.45 * sin(h * 0.37 + t * (1.0 + h % 3.0) * 0.5);
            sway / h * sin(x * h + h * h * 0.071)
        })
        .sum()
}

fn robot(t: f32, x: f32) -> f32 {
    let square = if x < 0.5 { 1.0 } else { -1.0 };
    let ring = sin(x * (1.0 + (t * 14.0).floor()));
    lerp(square * 0.8, square * ring, (t * 6.0).min(1.0))
}

fn shards(t: f32, x: f32) -> f32 {
    // A handful of overtones that change completely every few steps of the way.
    let at = t * 6.0;
    let part = |k: u32| -> f32 {
        let mut rng = Rng::new(9173 * (k + 1));
        (0..9)
            .map(|_| {
                let (n, phase) = ((rng.unit() * rng.unit() * 40.0).floor() + 1.0, rng.unit());
                sin(x * n + phase) * 0.38
            })
            .sum()
    };
    0.5 * sin(x) + lerp(part(at as u32), part(at as u32 + 1), at.fract())
}

/// One table with a version of every wave for each octave.
pub struct Table {
    levels: Vec<Level>,
    /// The waves for drawing, `POINTS` each, between -1 and 1.
    pub picture: Vec<[f32; POINTS]>,
}

struct Level {
    /// Samples in one wave; one more is stored so that the last can be blended with the first.
    size: usize,
    data: Vec<f32>,
}

/// Two waves of a table to blend between.
#[derive(Clone, Copy)]
pub struct Waves<'a> {
    a: &'a [f32],
    b: &'a [f32],
    blend: f32,
    size: f32,
}

impl Waves<'_> {
    /// `x` in `0..1`.
    #[inline(always)]
    pub fn at(&self, x: f32) -> f32 {
        let p = x * self.size;
        let i = (p as usize).min(self.a.len() - 2);
        let f = p - i as f32;
        let a = self.a[i] + (self.a[i + 1] - self.a[i]) * f;
        let b = self.b[i] + (self.b[i + 1] - self.b[i]) * f;
        a + (b - a) * self.blend
    }
}

impl Table {
    /// The waves at `position` whose overtones stay below half the sample rate when `step` of a
    /// cycle passes with every sample.
    pub fn waves(&self, position: f32, step: f32) -> Waves<'_> {
        // Level n has HARMONICS >> n overtones, which is allowed up to 0.5 / step.
        let level = (HARMONICS as f32 * step.max(1e-6) * 2.0).log2().ceil().clamp(0.0, (LEVELS - 1) as f32) as usize;
        let Level { size, data } = &self.levels[level];
        let at = position.clamp(0.0, 1.0) * (FRAMES - 1) as f32;
        let i = (at as usize).min(FRAMES - 2);
        let n = size + 1;
        Waves { a: &data[i * n..(i + 1) * n], b: &data[(i + 1) * n..(i + 2) * n], blend: at - i as f32, size: *size as f32 }
    }

    fn new(wave: Wave) -> Self {
        const N: usize = HARMONICS * 4;
        let mut spectra = Vec::with_capacity(FRAMES);
        for f in 0..FRAMES {
            let t = f as f32 / (FRAMES - 1) as f32;
            let mut re: Vec<f32> = (0..N).map(|i| wave(t, i as f32 / N as f32)).collect();
            let mut im = vec![0.0; N];
            fft(&mut re, &mut im);
            // No constant part, and equally loud.
            re[0] = 0.0;
            im[0] = 0.0;
            let power: f32 = (1..HARMONICS).map(|k| re[k] * re[k] + im[k] * im[k]).sum::<f32>().sqrt() / N as f32 * std::f32::consts::SQRT_2;
            let gain = 0.42 / power.max(1e-6) / N as f32;
            spectra.push((0..=HARMONICS).map(|k| (re[k] * gain, im[k] * gain)).collect::<Vec<_>>());
        }
        let build = |harmonics: usize, size: usize| {
            let mut data = Vec::with_capacity((size + 1) * FRAMES);
            for s in &spectra {
                let (mut re, mut im) = (vec![0.0; size], vec![0.0; size]);
                for k in 1..=harmonics.min(size / 2 - 1) {
                    // The highest ones fade out, or a cut edge would ring.
                    let edge = ((harmonics + 1 - k) as f32 / (harmonics as f32 * 0.2 + 1.0)).min(1.0);
                    let (a, b) = (s[k].0 * edge, s[k].1 * edge);
                    // The inverse transform is a forward one with the imaginary parts turned around.
                    (re[k], im[k]) = (a, -b);
                    (re[size - k], im[size - k]) = (a, b);
                }
                fft(&mut re, &mut im);
                data.extend_from_slice(&re);
                data.push(re[0]);
            }
            Level { size, data }
        };
        let levels = (0..LEVELS).map(|l| build(HARMONICS >> l, ((HARMONICS >> l) * 8).max(256))).collect();
        let drawing = build(40, POINTS);
        let picture = drawing
            .data
            .chunks_exact(POINTS + 1)
            .map(|w| {
                let peak = w.iter().fold(1e-6f32, |m, x| m.max(x.abs()));
                std::array::from_fn(|i| w[i] / peak)
            })
            .collect();
        Self { levels, picture }
    }
}

/// Fourier transform in place; the length is a power of two.
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let turns: Vec<(f32, f32)> = (0..n / 2).map(|k| (-TAU * k as f32 / n as f32).sin_cos()).map(|(s, c)| (c, s)).collect();
    let mut len = 2;
    while len <= n {
        let (half, stride) = (len / 2, n / len);
        for start in (0..n).step_by(len) {
            for k in 0..half {
                let (c, s) = turns[k * stride];
                let (a, b) = (start + k, start + k + half);
                let (x, y) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                (re[b], im[b]) = (re[a] - x, im[a] - y);
                (re[a], im[a]) = (re[a] + x, im[a] + y);
            }
        }
        len *= 2;
    }
}

/// All tables, calculated the first time and shared by every copy of the plugin.
pub fn tables() -> &'static [Table] {
    static ALL: OnceLock<Vec<Table>> = OnceLock::new();
    ALL.get_or_init(|| TABLES.iter().map(|(_, wave)| Table::new(*wave)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_waves_keep_their_fundamental_on_the_way() {
        for f in 0..FRAMES {
            let w = tables()[0].waves(f as f32 / (FRAMES - 1) as f32, 0.0005);
            let first: f32 = (0..512).map(|i| i as f32 / 512.0).map(|x| w.at(x) * sin(x)).sum::<f32>() / 256.0;
            assert!(first > 0.35, "{f}: {first}");
        }
    }

    #[test]
    fn a_sine_stays_a_sine() {
        let w = tables()[0].waves(0.0, 0.001);
        for i in 0..100 {
            let x = i as f32 / 100.0;
            assert!((w.at(x) - 0.42 * std::f32::consts::SQRT_2 * sin(x)).abs() < 0.01, "{x}: {}", w.at(x));
        }
    }

    #[test]
    fn every_wave_is_finite_and_about_as_loud() {
        for (t, (name, _)) in tables().iter().zip(TABLES) {
            for f in 0..FRAMES {
                let w = t.waves(f as f32 / (FRAMES - 1) as f32, 0.0005);
                let (sum, peak) = (0..512).map(|i| w.at(i as f32 / 512.0)).fold((0.0, 0.0f32), |(s, p), x| (s + x * x, p.max(x.abs())));
                let rms = (sum / 512.0f32).sqrt();
                assert!((0.33..0.5).contains(&rms) && peak < 4.0, "{name} {f}: {rms} {peak}");
            }
        }
    }

    #[test]
    fn high_notes_have_no_overtones_above_the_limit() {
        // At a fifth of the sample rate only two overtones fit, which is a smooth wave.
        let w = tables()[5].waves(0.5, 0.2);
        let steps = (0..256).map(|i| (w.at((i + 1) as f32 / 256.1) - w.at(i as f32 / 256.1)).abs()).fold(0.0, f32::max);
        assert!(steps < 0.05, "{steps}");
    }
}
