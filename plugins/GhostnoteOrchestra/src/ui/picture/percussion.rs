//! Percussion. What has a bar or a tube for each note has it in the right place.

use ghostnote_kit::ui::paint::*;

use super::is_black;
use super::pen::*;

/// The timpani, from the largest: middle, half the width, and the notes each is tuned to.
pub const TIMPANI: [(f32, f32, u8, u8); 4] = [(-262.0, 100.0, 0, 42), (-62.0, 88.0, 43, 48), (116.0, 78.0, 49, 54), (276.0, 68.0, 55, 127)];
pub const TIMPANI_Y: f32 = -46.0;

pub fn timpani(p: &mut Pen) {
    for (x, r, ..) in TIMPANI {
        let deep = r * 1.12;
        let y = TIMPANI_Y;
        for side in [-1.0f32, 1.0] {
            p.line(x + side * r * 0.86, y + 20.0, x + side * r * 0.6, 88.0, 5.0, Ink::hex(0x26282b));
            p.line(x + side * r * 0.86 - 1.0, y + 20.0, x + side * r * 0.6 - 1.0, 88.0, 1.2, Ink::hex(0x8b8f94));
        }
        let bowl = svg(&format!("M {} {y} C {} {} {} {} {x} {} C {} {} {} {} {} {y} Z", x - r, x - r, y + deep * 0.8, x - r * 0.5, y + deep, y + deep, x + r * 0.5, y + deep, x + r, y + deep * 0.8, x + r));
        p.shade(bowl.clone(), (x - r, 0.0), (x + r, 0.0), &[(0.0, COPPER.0), (0.2, COPPER.1), (0.32, COPPER.2), (0.45, COPPER.1), (0.8, COPPER.0.mix(COPPER.1, 0.4)), (0.93, COPPER.1), (1.0, COPPER.0)]);
        p.shade(bowl, (0.0, y), (0.0, y + deep), &[(0.0, Ink(0, 0, 0, 0.35)), (0.3, Ink(0, 0, 0, 0.0)), (1.0, Ink(0, 0, 0, 0.45))]);
        p.skin(x, y, r, r * 0.24, SILVER);
        for i in 0..7 {
            let a = std::f32::consts::PI * (0.06 + 0.88 * i as f32 / 6.0);
            let (rx, ry) = (x + (r + 4.0) * a.cos(), y + r * 0.26 * a.sin());
            p.line(rx, ry, rx, ry + 15.0, 3.4, SILVER.0);
            p.line(rx - 0.6, ry, rx - 0.6, ry + 14.0, 1.4, SILVER.2);
        }
    }
}

/// A stick with a head of felt or wood.
fn mallet(p: &mut Pen, from: (f32, f32), to: (f32, f32), head: f32, ink: Ink) {
    p.line(from.0 + 3.0, from.1 + 5.0, to.0 + 3.0, to.1 + 5.0, 4.0, SHADOW);
    p.line(from.0, from.1, to.0, to.1, 4.2, Ink::hex(0x8a5d2e));
    p.line(from.0, from.1 - 0.9, to.0, to.1 - 0.9, 1.2, Ink::hex(0xe2b878));
    p.glow(ellipse(to.0, to.1, head, head), to.0 - head * 0.3, to.1 - head * 0.4, head * 1.5, &[(0.0, ink.mix(Ink::hex(0xffffff), 0.35)), (0.6, ink), (1.0, ink.mix(Ink::hex(0), 0.55))]);
}

pub fn bass_drum(p: &mut Pen) {
    for side in [-1.0f32, 1.0] {
        p.line(side * 60.0, 60.0, side * 112.0, 91.0, 7.0, Ink::hex(0x2c2e31));
    }
    p.glow(ellipse(20.0, 0.0, 94.0, 88.0), 0.0, -20.0, 130.0, &[(0.0, Ink::hex(0x7a2c1c)), (1.0, Ink::hex(0x1f0905))]);
    p.fill(ellipse(0.0, 0.0, 92.0, 88.0), Ink::hex(0x1f0905));
    p.skin(0.0, 0.0, 78.0, 78.0, Tone::hex(0x3a150c, 0x8f3a22, 0xe08e66));
    for i in 0..12 {
        let (s, k) = (std::f32::consts::TAU * (i as f32 + 0.5) / 12.0).sin_cos();
        p.line(k * 73.0, s * 73.0, k * 88.0, s * 88.0, 4.6, SILVER.0);
        p.line(k * 74.0 - 0.6, s * 74.0 - 0.6, k * 87.0 - 0.6, s * 87.0 - 0.6, 1.8, SILVER.2);
    }
    mallet(p, (300.0, 66.0), (126.0, 20.0), 22.0, Ink::hex(0xd8cfb8));
}

pub fn snare(p: &mut Pen) {
    let (r, top, deep) = (150.0, -30.0, 74.0);
    let shell = svg(&format!("M {} {top} L {} {} C {} {} {} {} {r} {} L {r} {top} Z", -r, -r, top + deep, -r, top + deep + 46.0, r, top + deep + 46.0, top + deep));
    p.fill(ellipse(4.0, 78.0, r + 10.0, 16.0), SHADOW);
    p.shade(shell, (-r, 0.0), (r, 0.0), &[(0.0, SILVER.0), (0.16, SILVER.1), (0.27, SILVER.2), (0.4, SILVER.1), (0.75, SILVER.0), (0.9, SILVER.1), (1.0, SILVER.0)]);
    for (y, w) in [(top + deep, 6.0), (top + 6.0, 5.0)] {
        let hoop = svg(&format!("M {} {y} C {} {} {} {} {} {y}", -r - 3.0, -r - 3.0, y + 46.0, r + 3.0, y + 46.0, r + 3.0));
        p.stroke(hoop.clone(), w + 2.0, SILVER.0);
        p.stroke(hoop, w * 0.5, SILVER.2);
    }
    p.skin(0.0, top, r, 36.0, SILVER);
    for i in 0..8 {
        let a = std::f32::consts::PI * (0.05 + 0.9 * i as f32 / 7.0);
        let (x, y) = ((r + 3.0) * a.cos(), top + 36.0 * a.sin());
        p.line(x, y + 2.0, x, y + deep, 2.4, SILVER.2);
        p.round(x - 5.0, y + deep * 0.36, 10.0, 24.0, 3.0, SILVER.0);
        p.round(x - 4.0, y + deep * 0.36, 5.0, 22.0, 2.5, SILVER.1);
    }
    mallet(p, (250.0, -80.0), (24.0, -34.0), 5.0, Ink::hex(0xc79a5a));
    mallet(p, (-250.0, -76.0), (-30.0, -28.0), 5.0, Ink::hex(0xc79a5a));
}

pub fn crash(p: &mut Pen) {
    for (x, turn) in [(-118.0, -16.0), (118.0, 14.0)] {
        let mut p = p.to(x, 0.0, 1.0, turn);
        p.dish(0.0, 0.0, 82.0, 88.0, BRONZE, 14);
        p.dish(0.0, 0.0, 22.0, 23.0, BRONZE, 2);
        p.stroke(svg("M -7 -4 C -30 -40 30 -40 7 -4"), 7.0, Ink::hex(0x24140c));
        p.stroke(svg("M -7 -5 C -28 -39 28 -39 7 -5"), 2.0, Ink::hex(0x7a4a2c));
        p.circle(0.0, 0.0, 6.0, Ink::hex(0x24140c));
    }
}

pub fn suspended(p: &mut Pen) {
    p.line(0.0, -30.0, 0.0, 92.0, 7.0, SILVER.0);
    p.line(-1.0, -30.0, -1.0, 92.0, 2.2, SILVER.2);
    for side in [-1.0f32, 1.0] {
        p.line(0.0, 66.0, side * 70.0, 92.0, 6.0, SILVER.0);
        p.line(0.0, 65.0, side * 70.0, 91.0, 1.8, SILVER.1);
    }
    p.dish(0.0, -14.0, 220.0, 46.0, BRONZE, 18);
    p.dish(0.0, -22.0, 46.0, 14.0, BRONZE, 2);
    p.round(-5.0, -50.0, 10.0, 22.0, 3.0, Ink::hex(0x2a2a2a));
    p.round(-9.0, -40.0, 18.0, 8.0, 3.0, Ink::hex(0x8a2f22));
    mallet(p, (330.0, -78.0), (150.0, -32.0), 13.0, Ink::hex(0xb9c4cc));
    mallet(p, (-330.0, -72.0), (-150.0, -28.0), 13.0, Ink::hex(0xb9c4cc));
}

pub fn tam_tam(p: &mut Pen) {
    for side in [-1.0f32, 1.0] {
        p.to(side * 128.0, 0.0, 1.0, 90.0).lathe(&[(-91.0, 5.0), (92.0, 6.0)], BLACKWOOD);
        p.line(side * 40.0, -90.0, side * 32.0, -72.0, 2.0, Ink::hex(0xcab98f));
    }
    p.to(0.0, -86.0, 1.0, 0.0).lathe(&[(-134.0, 5.0), (134.0, 5.0)], BLACKWOOD);
    p.dish(0.0, 6.0, 84.0, 84.0, Tone::hex(0x1d1206, 0x7c5a26, 0xe6c47c), 9);
    p.glow(ellipse(0.0, 6.0, 40.0, 40.0), -10.0, -6.0, 46.0, &[(0.0, Ink::hex(0x4a3518)), (0.8, Ink(48, 32, 12, 0.7)), (1.0, Ink(48, 32, 12, 0.0))]);
    // Hammer marks.
    for i in 0..60 {
        let a = i as f32 * 2.399;
        let r = 6.0 + 9.6 * (i as f32).sqrt();
        p.circle(r * a.cos(), 6.0 + r * a.sin(), 2.6, Ink(255, 236, 180, 0.07));
        p.circle(r * a.cos() + 1.0, 7.4 + r * a.sin(), 2.2, Ink(0, 0, 0, 0.1));
    }
    mallet(p, (300.0, 70.0), (118.0, 24.0), 19.0, Ink::hex(0x9c3325));
}

pub fn triangle(p: &mut Pen) {
    p.line(0.0, -92.0, 0.0, -66.0, 1.6, Ink::hex(0xd9c9a0));
    p.tube("M 34 62 L 84 62 C 94 62 96 56 91 48 L 8 -62 C 3 -70 -3 -70 -8 -62 L -91 48 C -96 56 -94 62 -84 62 L 10 62", 10.0, SILVER);
    p.to(210.0, 0.0, 1.0, -28.0).lathe(&[(-110.0, 3.4), (96.0, 3.4), (100.0, 5.0), (104.0, 5.0)], SILVER);
}

pub fn tambourine(p: &mut Pen) {
    p.fill(ellipse(4.0, 8.0, 172.0, 80.0), SHADOW);
    p.shade(svg("M -170 -12 L -170 14 C -170 108 170 108 170 14 L 170 -12 Z"), (-170.0, 0.0), (170.0, 0.0), &[(0.0, Ink::hex(0x3b1b0a)), (0.3, Ink::hex(0xc98546)), (0.6, Ink::hex(0x8a4d20)), (1.0, Ink::hex(0x2c1307))]);
    p.skin(0.0, -12.0, 166.0, 66.0, Tone::hex(0x4c260e, 0xa9662f, 0xf0bd7e));
    for i in 0..7 {
        let a = std::f32::consts::PI * (0.08 + 0.84 * i as f32 / 6.0);
        let (x, y) = (171.0 * a.cos(), 3.0 + 70.0 * a.sin());
        let w = 5.0 + 15.0 * a.sin();
        p.round(x - w - 3.0, y - 8.0, w * 2.0 + 6.0, 16.0, 4.0, Ink::hex(0x180a04));
        for dy in [-3.0, 3.0] {
            p.shade(ellipse(x, y + dy, w, 3.2), (x - w, 0.0), (x + w, 0.0), &[(0.0, BRONZE.0), (0.35, BRONZE.2), (0.6, BRONZE.1), (1.0, BRONZE.0)]);
        }
    }
}

/// A bar for every note: the front row for the white keys, the back one for the black.
pub fn bars((low, high): (u8, u8)) -> Vec<(u8, [f32; 4])> {
    let whites = (low..=high).filter(|n| !is_black(*n)).count() as f32;
    let step = (764.0 / whites).min(34.0);
    let left = -step * whites * 0.5;
    (low..=high)
        .map(|n| {
            let place = (low..n).filter(|k| !is_black(*k)).count() as f32;
            let t = (n - low) as f32 / (high - low) as f32;
            let long = 92.0 - 38.0 * t;
            if is_black(n) {
                (n, [left + step * place - step * 0.44, -43.0 - long * 0.5, step * 0.88, long])
            } else {
                (n, [left + step * place + step * 0.06, 41.0 - long * 0.5, step * 0.88, long])
            }
        })
        .collect()
}

/// Xylophone, marimba, vibraphone or glockenspiel, by what its bars and resonators are made of.
pub fn keyboard(p: &mut Pen, range: (u8, u8), bar: Tone, tubes: Option<Tone>) {
    let bars = bars(range);
    let (first, last) = (bars[0].1, bars[bars.len() - 1].1);
    let (left, right) = (first[0] - 14.0, last[0] + last[2] + 14.0);
    if let Some(tone) = tubes {
        for (_, [x, y, w, h]) in &bars {
            p.shade(rounded(x + 1.0, y + h * 0.5, w - 2.0, h * 0.5 + 14.0, 3.0), (*x, 0.0), (x + w, 0.0), &[(0.0, tone.0), (0.35, tone.2.mix(tone.1, 0.4)), (1.0, tone.0)]);
        }
    }
    // The rails that the bars rest on, closer together where they are shorter.
    for (y, spread) in [(41.0f32, 1.0f32), (41.0, -1.0), (-43.0, 1.0), (-43.0, -1.0)] {
        let at = |b: [f32; 4]| y + spread * b[3] * 0.28;
        p.line(left, at(first), right, at(last), 7.0, Ink::hex(0x120c09));
        p.line(left, at(first) - 1.6, right, at(last) - 1.6, 1.4, Ink::hex(0x59412f));
    }
    for (_, [x, y, w, h]) in &bars {
        p.round(x + 1.5, y + 3.0, *w, *h, 2.4, Ink(0, 0, 0, 0.5));
        p.shade(rounded(*x, *y, *w, *h, 2.4), (*x, 0.0), (x + w, 0.0), &[(0.0, bar.1), (0.25, bar.2.mix(bar.1, 0.45)), (0.6, bar.1), (1.0, bar.0)]);
        p.shade(rounded(*x, *y, *w, *h, 2.4), (0.0, *y), (0.0, y + h), &[(0.0, Ink(255, 255, 255, 0.16)), (0.5, Ink(255, 255, 255, 0.0)), (1.0, Ink(0, 0, 0, 0.25))]);
        for k in [0.22, 0.78] {
            p.circle(x + w * 0.5, y + h * k, (w * 0.12).min(2.0), Ink(0, 0, 0, 0.55));
        }
    }
}

/// A hanging tube for every note.
pub fn tubes((low, high): (u8, u8)) -> Vec<(u8, [f32; 4])> {
    let whites = (low..=high).filter(|n| !is_black(*n)).count() as f32;
    let step = 54.0;
    let left = -step * whites * 0.5;
    (low..=high)
        .map(|n| {
            let place = (low..n).filter(|k| !is_black(*k)).count() as f32;
            let long = 146.0 - 46.0 * (n - low) as f32 / (high - low) as f32;
            let x = left + step * place + if is_black(n) { 0.0 } else { step * 0.5 };
            (n, [x - 10.0, -66.0, 20.0, if is_black(n) { long - 12.0 } else { long }])
        })
        .collect()
}

pub fn tubular_bells(p: &mut Pen, range: (u8, u8)) {
    let tubes = tubes(range);
    let ends = (tubes[0].1[0] - 34.0, tubes[tubes.len() - 1].1[0] + 54.0);
    for x in [ends.0, ends.1] {
        p.to(x, 0.0, 1.0, 90.0).lathe(&[(-88.0, 5.0), (92.0, 6.0)], BLACKWOOD);
    }
    for black in [true, false] {
        for (n, [x, y, w, h]) in tubes.iter().filter(|t| is_black(t.0) == black) {
            let tone = if is_black(*n) { Tone(BRONZE.0, BRONZE.1.mix(BRONZE.0, 0.35), BRONZE.1) } else { BRONZE };
            p.line(x + w * 0.5, -80.0, x + w * 0.5, *y, 1.4, Ink::hex(0xb7ab8c));
            p.round(x + 3.0, y + 3.0, *w, *h, 3.0, SHADOW);
            p.shade(rounded(*x, *y, *w, *h, 3.0), (*x, 0.0), (x + w, 0.0), &[(0.0, tone.0), (0.3, tone.2), (0.55, tone.1), (1.0, tone.0)]);
            p.round(x - 1.0, y - 3.0, w + 2.0, 9.0, 3.0, tone.0);
            p.round(x + 1.0, y - 2.0, w * 0.5, 6.0, 2.0, tone.2);
        }
    }
    p.to(0.0, -82.0, 1.0, 0.0).lathe(&[(ends.0 - 8.0, 6.0), (ends.1 + 8.0, 6.0)], BLACKWOOD);
}
