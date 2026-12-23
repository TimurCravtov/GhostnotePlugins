//! The stage seen from above, with a dot for every instrument, and the keyboard.

use ghostnote_kit::ui::inside;
use ghostnote_kit::ui::paint::*;

use super::picture::is_black;
use super::{family_of, members};
use crate::dsp::model::{MODELS, Sound};

const STAGE: [f32; 4] = [12.0, 132.0, 212.0, 138.0];
/// The keyboard.
pub const KEYS: [f32; 4] = [12.0, 328.0, 1016.0, 74.0];

const LOW: u8 = 21;
const HIGH: u8 = 108;
const WHITES: f32 = 52.0;
const WHITE_W: f32 = KEYS[2] / WHITES;
const BLACK_W: f32 = WHITE_W * 0.6;
const BLACK_H: f32 = KEYS[3] * 0.6;

/// Left edge and width of a key.
fn key_span(n: u8) -> (f32, f32) {
    let whites = (LOW..n).filter(|k| !is_black(*k)).count() as f32;
    let x = KEYS[0] + whites * WHITE_W;
    if is_black(n) { (x - BLACK_W * 0.5, BLACK_W) } else { (x, WHITE_W) }
}

pub fn key_at(x: f32, y: f32) -> Option<u8> {
    if !inside(KEYS, x, y) {
        return None;
    }
    let on = |n: &u8| {
        let (left, w) = key_span(*n);
        x >= left && x < left + w
    };
    let black = (LOW..=HIGH).filter(|n| is_black(*n)).find(on).filter(|_| y < KEYS[1] + BLACK_H);
    black.or_else(|| (LOW..=HIGH).filter(|n| !is_black(*n)).find(on))
}

#[allow(clippy::too_many_arguments)]
fn key(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, r: f32, top: Ink, bottom: Ink) {
    if let Some(p) = rounded(x, y, w, h, r) {
        c.fill_with(&p, linear(x, y, x, y + h, &[(0.0, top), (1.0, bottom)]), None);
    }
}

pub fn draw_keys(c: &mut Canvas, range: (u8, u8), down: &[u8], hover: Option<u8>) {
    let [x, y, w, h] = KEYS;
    c.rect(x, y, w, h, theme::BG);
    let ink = |n: u8, plain: Ink| {
        let base = if (range.0..=range.1).contains(&n) { plain } else { theme::PANEL.mix(plain, 0.16) };
        if down.contains(&n) {
            theme::ACCENT
        } else if hover == Some(n) {
            base.mix(Ink::hex(0x9a9a9a), 0.35)
        } else {
            base
        }
    };
    for n in (LOW..=HIGH).filter(|n| !is_black(*n)) {
        let (kx, kw) = key_span(n);
        let top = ink(n, Ink::hex(0xd6d3cb));
        key(c, kx + 0.5, y, kw - 1.0, h, 3.0, top, top.mix(Ink::hex(0), 0.14));
        if n % 12 == 0 {
            let dark = (range.0..=range.1).contains(&n);
            let label = if dark { Ink::hex(0x4a4a4a) } else { theme::TEXT_DIM };
            c.text(kx + kw * 0.5, y + h - 9.0, 9.5, false, Align::Center, label, &format!("C{}", n as i32 / 12 - 1));
        }
    }
    for n in (LOW..=HIGH).filter(|n| is_black(*n)) {
        let (kx, kw) = key_span(n);
        c.round(kx - 0.5, y - 1.0, kw + 1.0, BLACK_H + 1.5, 2.5, theme::BG);
        let top = ink(n, Ink::hex(0x4a4847));
        key(c, kx + 0.5, y, kw - 1.0, BLACK_H, 2.0, top.mix(Ink::hex(0), 0.45), top);
    }
}

/// Where an instrument sits, as a point in the window.
fn seat(m: usize) -> (f32, f32) {
    let [x, y, w, h] = STAGE;
    let (side, depth) = MODELS[m].seat;
    // Rows bend towards the conductor, who stands at the bottom.
    let up = 0.2 + depth * 0.72 - side * side * 0.16;
    (x + w * (0.5 + side * 0.44), y + h * (1.0 - up.clamp(0.08, 0.92)))
}

/// Instruments an ensemble is made of; the instrument itself for the others.
pub fn who(m: usize) -> Vec<usize> {
    let model = &MODELS[m];
    let Sound::Zones(zones) = model.sound else { return vec![m] };
    let mut out: Vec<usize> = (model.range.0..=model.range.1).flat_map(|n| zones(n).into_iter().flatten().map(|l| l.0)).collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// The instrument of the open family whose dot is under the mouse.
pub fn seat_at(family: usize, x: f32, y: f32) -> Option<usize> {
    let far = |m: &usize| {
        let (sx, sy) = seat(*m);
        (sx - x).hypot(sy - y)
    };
    members(family)
        .filter(|m| !matches!(MODELS[*m].sound, Sound::Zones(_)))
        .min_by(|a, b| far(a).total_cmp(&far(b)))
        .filter(|m| far(m) < 6.0)
}

/// The empty stage: its rows, and the conductor.
pub fn back(c: &mut Canvas) {
    let [x, y, w, h] = STAGE;
    for depth in [0.18f32, 0.48, 0.76, 0.95] {
        let point = |side: f32| {
            let up = 0.2 + depth * 0.72 - side * side * 0.16;
            (x + w * (0.5 + side * 0.46), y + h * (1.0 - up))
        };
        for i in 0..24 {
            let (a, b) = (point(i as f32 / 12.0 - 1.0), point((i + 1) as f32 / 12.0 - 1.0));
            c.line(a.0, a.1, b.0, b.1, 1.0, Ink(255, 255, 255, 0.1));
        }
    }
    c.round(x + w * 0.5 - 6.0, y + h - 5.0, 12.0, 4.0, 1.5, theme::TRACK);
}

pub fn draw(c: &mut Canvas, family: usize, now: usize, hot: Option<usize>) {
    let [x, y, _, h] = STAGE;
    for m in (0..MODELS.len()).filter(|m| !matches!(MODELS[*m].sound, Sound::Zones(_))) {
        let (sx, sy) = seat(m);
        let ink = if family_of(m) == family { theme::TEXT_SUB } else { theme::TRACK };
        c.circle(sx, sy, 2.2, ink);
    }
    for m in who(now) {
        let (sx, sy) = seat(m);
        c.circle(sx, sy, 4.0, theme::TEXT_HI);
    }
    if let Some(m) = hot {
        for m in who(m) {
            let (sx, sy) = seat(m);
            c.ring(sx, sy, 6.0, 1.2, theme::TEXT);
        }
    }
    let shown = hot.unwrap_or(now);
    c.text(x + 8.0, y - 7.0, 14.0, true, Align::Left, theme::TEXT_HI, MODELS[shown].name);
    let (low, high) = MODELS[shown].range;
    let name = |n: u8| format!("{}{}", ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"][n as usize % 12], n as i32 / 12 - 1);
    let text = match &MODELS[shown].sound {
        Sound::Struck(s) if s.fixed.is_some() => "no fixed pitch".to_string(),
        _ => format!("{} to {}", name(low), name(high)),
    };
    c.text(x + 8.0, y + h + 10.0, 10.5, false, Align::Left, theme::TEXT_SUB, &text);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_can_be_pressed() {
        for n in LOW..=HIGH {
            let (x, w) = key_span(n);
            let y = KEYS[1] + if is_black(n) { 5.0 } else { KEYS[3] - 5.0 };
            assert_eq!(key_at(x + w * 0.5, y), Some(n));
        }
        assert!((key_span(HIGH).0 + WHITE_W - KEYS[0] - KEYS[2]).abs() < 0.1);
    }

    #[test]
    fn everybody_sits_on_the_stage() {
        for m in 0..MODELS.len() {
            let (x, y) = seat(m);
            assert!(inside(STAGE, x, y), "{}", MODELS[m].name);
        }
    }
}
