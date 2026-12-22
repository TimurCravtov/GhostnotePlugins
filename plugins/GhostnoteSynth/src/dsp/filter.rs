//! The filter of a voice, in stereo. All kinds are built on the same state variable filter except
//! the comb, which is a tuned echo.

use ghostnote_kit::dsp::util::{Line, flush, lerp, lerp_log, soft};

/// Second-order state variable filter (Zavalishin's, solved without a delay in the loop).
#[derive(Clone, Copy, Default)]
struct Svf {
    a: f32,
    b: f32,
}

#[derive(Clone, Copy, Default)]
struct Tuning {
    g: f32,
    k: f32,
    norm: f32,
}

impl Tuning {
    fn new(hz: f32, k: f32, sr: f32) -> Self {
        let g = (std::f32::consts::PI * (hz / sr).clamp(0.0002, 0.47)).tan();
        Self { g, k, norm: 1.0 / (1.0 + g * (g + k)) }
    }
}

impl Svf {
    /// Low, band and high output.
    #[inline(always)]
    fn run(&mut self, x: f32, t: &Tuning) -> (f32, f32, f32) {
        let high = (x - (t.g + t.k) * self.a - self.b) * t.norm;
        let band = t.g * high + self.a;
        let low = t.g * band + self.b;
        self.a = flush(t.g * high + band);
        self.b = flush(t.g * band + low);
        (low, band, high)
    }
}

/// Formants of ah, eh, ee, oh, oo at the middle of the cutoff's range, in Hz.
const VOWELS: [[f32; 3]; 5] =
    [[300.0, 870.0, 2240.0], [570.0, 840.0, 2410.0], [730.0, 1090.0, 2440.0], [530.0, 1840.0, 2480.0], [270.0, 2290.0, 3010.0]];

pub struct Filter {
    sr: f32,
    /// Three stages for each side.
    stages: [[Svf; 3]; 2],
    comb: [Line; 2],
    damp: [f32; 2],
    tuning: [Tuning; 3],
    levels: [f32; 3],
    delay: f32,
    /// Where the comb is on the way to `delay`, for each side; 0 when it hasn't started.
    now: [f32; 2],
    feedback: f32,
    kind: usize,
}

impl Filter {
    pub fn new(sr: f32) -> Self {
        let line = || Line::new((sr / 18.0) as usize);
        Self {
            sr,
            stages: Default::default(),
            comb: [line(), line()],
            damp: [0.0; 2],
            tuning: Default::default(),
            levels: [1.0; 3],
            delay: 0.0,
            now: [0.0; 2],
            feedback: 0.0,
            kind: 0,
        }
    }

    pub fn clear(&mut self) {
        self.stages = Default::default();
        self.damp = [0.0; 2];
        self.now = [0.0; 2];
        self.comb.iter_mut().for_each(Line::clear);
    }

    /// `hz` is the cutoff, `reso` 0 to 1.
    pub fn set(&mut self, kind: usize, hz: f32, reso: f32) {
        self.kind = kind;
        let k = lerp(1.6, 0.06, reso.powf(0.6));
        match kind {
            2 => {
                // Only the second stage rings.
                self.tuning[0] = Tuning::new(hz, 1.5, self.sr);
                self.tuning[1] = Tuning::new(hz, k.min(0.95), self.sr);
            }
            6 => {
                self.delay = (self.sr / hz.max(20.0)).clamp(2.0, self.sr / 19.0);
                self.feedback = lerp(0.3, 0.985, reso.sqrt());
            }
            7 => {
                // The cutoff goes from oo to ee and moves everything up a little, too.
                let at = ((hz / 60.0).max(1.0).log2() / 7.4).clamp(0.0, 0.9999) * 4.0;
                let (i, f) = (at as usize, at.fract());
                let shift = lerp(0.8, 1.35, at / 4.0);
                for n in 0..3 {
                    let formant = lerp_log(VOWELS[i][n], VOWELS[i + 1][n], f) * shift;
                    self.tuning[n] = Tuning::new(formant, lerp(0.5, 0.07, reso), self.sr);
                    self.levels[n] = [1.0, 0.8, 0.45][n];
                }
            }
            8 => {
                for (n, r) in [0.38, 1.0, 2.6].into_iter().enumerate() {
                    self.tuning[n] = Tuning::new(hz * r, lerp(1.6, 0.35, reso), self.sr);
                }
            }
            _ => self.tuning[0] = Tuning::new(hz, k, self.sr),
        }
    }

    #[inline]
    pub fn run(&mut self, side: usize, x: f32) -> f32 {
        let s = &mut self.stages[side];
        let t = &self.tuning;
        match self.kind {
            1 => s[0].run(x, &t[0]).0,
            2 => {
                let first = s[0].run(x, &t[0]).0;
                s[1].run(first, &t[1]).0
            }
            3 => s[0].run(x, &t[0]).2,
            4 => s[0].run(x, &t[0]).1 * (0.5 + 0.5 * t[0].k) * 1.3,
            5 => x - t[0].k * s[0].run(x, &t[0]).1,
            6 => {
                let line = &mut self.comb[side];
                let now = &mut self.now[side];
                // A jump would click.
                *now = if *now == 0.0 { self.delay } else { *now + 0.02 * (self.delay - *now) };
                let back = line.read(*now - 1.0);
                self.damp[side] = flush(self.damp[side] + 0.55 * (back - self.damp[side]));
                let y = x * 0.6 + self.damp[side] * self.feedback;
                line.push(soft(y));
                y
            }
            7 => {
                let mut y = 0.07 * x;
                for n in 0..3 {
                    // Louder the wider it is, so that sharp formants don't disappear.
                    y += self.levels[n] * s[n].run(x, &t[n]).1 * (t[n].k + 0.22);
                }
                y * 2.1
            }
            8 => {
                let mut y = x;
                for n in 0..3 {
                    y -= 2.0 * t[n].k * s[n].run(y, &t[n]).1;
                }
                0.5 * (x + y)
            }
            _ => x,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gain(kind: usize, cutoff: f32, reso: f32, hz: f32) -> f32 {
        let mut f = Filter::new(48_000.0);
        f.set(kind, cutoff, reso);
        let mut peak = 0.0f32;
        for i in 0..24_000 {
            let y = f.run(0, 0.1 * (std::f32::consts::TAU * hz * i as f32 / 48_000.0).sin());
            if i > 12_000 {
                peak = peak.max(y.abs());
            }
        }
        20.0 * (peak * 10.0).max(1e-6).log10()
    }

    #[test]
    fn low_high_and_notch_do_what_they_say() {
        assert!(gain(1, 1000.0, 0.1, 100.0).abs() < 1.0 && gain(1, 1000.0, 0.1, 8000.0) < -30.0);
        assert!(gain(2, 1000.0, 0.1, 100.0).abs() < 1.0 && gain(2, 1000.0, 0.1, 8000.0) < -60.0);
        assert!(gain(3, 1000.0, 0.1, 8000.0).abs() < 1.0 && gain(3, 1000.0, 0.1, 100.0) < -30.0);
        assert!(gain(5, 1000.0, 0.3, 1000.0) < -30.0 && gain(5, 1000.0, 0.3, 100.0).abs() < 1.0);
    }

    #[test]
    fn nothing_runs_away() {
        for kind in 0..9 {
            for hz in [20.0, 200.0, 2000.0, 20_000.0] {
                let g = gain(kind, hz, 1.0, hz.min(15_000.0));
                assert!(g < 32.0, "{kind} at {hz} Hz: {g} dB");
            }
        }
    }
}
