//! What moves the sound: the shapes of the wobble lane and the LFOs.

use ghostnote_kit::dsp::util::Rng;

/// One wobble from closed (0) to open (1) and back, `x` in `0..1`.
pub fn wobble(shape: usize, x: f32) -> f32 {
    match shape {
        0 => 0.5 - 0.5 * (std::f32::consts::TAU * x).cos(),
        1 => 1.0 - (2.0 * x - 1.0).abs(),
        // Opens at once and closes slowly, or the other way around.
        2 => (x * 40.0).min(1.0) * (1.0 - x).powf(1.6),
        3 => x.powf(1.8) * ((1.0 - x) * 24.0).min(1.0),
        _ => ((x * 60.0).min(1.0) * ((0.5 - x) * 60.0).clamp(0.0, 1.0)).max(0.0),
    }
}

fn random(cycle: u32) -> f32 {
    let mut rng = Rng::new(cycle.wrapping_mul(2_654_435_761) ^ 0x9E37);
    rng.bipolar();
    rng.bipolar()
}

/// An LFO between -1 and 1. The random shapes have eight values in a cycle, different every time.
pub fn lfo(shape: usize, x: f32, cycle: u32) -> f32 {
    match shape {
        0 => (std::f32::consts::TAU * x).sin(),
        1 => 1.0 - 4.0 * ((x + 0.25).fract() - 0.5).abs(),
        2 => 2.0 * x - 1.0,
        3 => 1.0 - 2.0 * x,
        4 => if x < 0.5 { 1.0 } else { -1.0 },
        _ => {
            let at = x * 8.0;
            let n = cycle.wrapping_mul(8).wrapping_add(at as u32);
            if shape == 5 {
                return random(n);
            }
            let f = at.fract();
            random(n) + (random(n.wrapping_add(1)) - random(n)) * f * f * (3.0 - 2.0 * f)
        }
    }
}
