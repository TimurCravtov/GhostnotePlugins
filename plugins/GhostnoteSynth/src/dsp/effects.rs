//! Distortion and the squash, a compressor in three bands that also lifts what is quiet.

use ghostnote_kit::dsp::util::{Biquad, Oversampler, db, lerp};

pub struct Distortion {
    over: [Oversampler; 2],
    /// Take the clean sound along, or parts of it would cancel out when it is mixed in.
    clean: [Oversampler; 2],
    /// Keeps a constant part, which the tube makes, out of what follows.
    block: [(f32, f32); 2],
    held: [f32; 2],
    count: f32,
    low: f32,
    sr: f32,
}

pub fn shape(mode: usize, x: f32) -> f32 {
    match mode {
        0 => {
            let x = x + 0.22;
            if x > 0.0 { 1.0 - (-x * 1.1).exp() } else { (x * 0.9).tanh() }
        }
        1 => x.clamp(-0.85, 0.85) + 0.15 * x.tanh(),
        _ => (x * 1.25).sin(),
    }
}

impl Distortion {
    pub fn new(sr: f32) -> Self {
        Self { over: [Oversampler::new(), Oversampler::new()], clean: [Oversampler::new(), Oversampler::new()], block: [(0.0, 0.0); 2], held: [0.0; 2], count: 0.0, low: 1.0 - 60.0 / sr, sr }
    }

    pub fn run(&mut self, l: &mut [f32], r: &mut [f32], mode: usize, drive: f32, mix: f32) {
        if mix < 0.001 {
            return;
        }
        let gain = db(drive * 36.0);
        // Louder in is a little louder out, not as loud as the gain.
        let level = db(-3.0 - drive * if mode == 2 { 3.0 } else { 6.0 });
        let hold = (self.sr / lerp(16_000.0, 900.0, drive.powf(0.7))).max(1.0);
        let steps = lerp(64.0, 3.0, drive.sqrt());
        for (l, r) in l.iter_mut().zip(r.iter_mut()) {
            if mode == 3 {
                self.count += 1.0;
                let next = self.count >= hold;
                if next {
                    self.count -= hold;
                }
                for (side, x) in [l, r].into_iter().enumerate() {
                    if next {
                        self.held[side] = (*x * steps).round() / steps;
                    }
                    *x += mix * (self.held[side] - *x);
                }
                continue;
            }
            for (side, x) in [l, r].into_iter().enumerate() {
                let y = self.over[side].run(*x * gain, |v| shape(mode, v)) * level;
                let (px, py) = self.block[side];
                let wet = y - px + self.low * py;
                self.block[side] = (y, wet);
                let dry = self.clean[side].run(*x, |v| v);
                *x = dry + mix * (wet - dry);
            }
        }
    }
}

struct Band {
    level: f32,
}

/// Splits into three bands and brings each to about the same level, from above and from below.
pub struct Squash {
    sr: f32,
    /// Two filters in a row for each side: below the first border, above it, below the second, above.
    split: [[[Biquad; 2]; 4]; 2],
    /// Turns the lowest band's phase like the second border does the others.
    align: [[[Biquad; 2]; 2]; 2],
    bands: [Band; 3],
}

const BORDERS: [f32; 2] = [130.0, 2400.0];

impl Squash {
    pub fn new(sr: f32) -> Self {
        let q = std::f32::consts::FRAC_1_SQRT_2;
        let pair = |hz: f32, high: bool| {
            let mut b = Biquad::default();
            if high { b.highpass(hz, q, sr) } else { b.lowpass(hz, q, sr) }
            [b; 2]
        };
        let split = [pair(BORDERS[0], false), pair(BORDERS[0], true), pair(BORDERS[1], false), pair(BORDERS[1], true)];
        let align = [split[2], split[3]];
        Self { sr, split: [split; 2], align: [align; 2], bands: [0; 3].map(|_| Band { level: 0.0 }) }
    }

    pub fn run(&mut self, l: &mut [f32], r: &mut [f32], amount: f32) {
        if amount < 0.001 {
            return;
        }
        let (up, down) = (1.0 - (-1.0 / (0.003 * self.sr)).exp(), 1.0 - (-1.0 / (0.07 * self.sr)).exp());
        for (l, r) in l.iter_mut().zip(r.iter_mut()) {
            let split = |s: &mut [[Biquad; 2]; 4], a: &mut [[Biquad; 2]; 2], x: f32| {
                let two = |f: &mut [Biquad; 2], x: f32| {
                    let y = f[0].run(x);
                    f[1].run(y)
                };
                let low = two(&mut s[0], x);
                let rest = two(&mut s[1], x);
                [two(&mut a[0], low) + two(&mut a[1], low), two(&mut s[2], rest), two(&mut s[3], rest)]
            };
            let a = split(&mut self.split[0], &mut self.align[0], *l);
            let b = split(&mut self.split[1], &mut self.align[1], *r);
            let (mut wl, mut wr) = (0.0, 0.0);
            for (i, band) in self.bands.iter_mut().enumerate() {
                let now = a[i].abs().max(b[i].abs());
                band.level += (if now > band.level { up } else { down }) * (now - band.level);
                // Towards the target, but silence stays silent.
                let target = [0.3, 0.26, 0.15][i];
                let gain = if band.level > target {
                    (target / band.level).powf(0.72)
                } else {
                    (target / (band.level + 0.012)).powf(0.45).clamp(1.0, 6.0) * (band.level / 0.002).min(1.0)
                };
                let gain = gain * 1.25;
                wl += a[i] * gain;
                wr += b[i] * gain;
            }
            *l += amount * (wl - *l);
            *r += amount * (wr - *r);
        }
    }
}
