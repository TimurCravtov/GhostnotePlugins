//! The parts the controls are made of: metal plates, knobs, switches and displays.
//!
//! Light always comes from above. What never moves is drawn once per window size and then copied.

use std::f32::consts::{PI, TAU};

use tiny_skia::{PathBuilder, Pixmap, PixmapPaint, Transform};

use super::paint::*;
use super::{A0, SWEEP};

const WHITE: Ink = Ink::hex(0xffffff);
const BLACK: Ink = Ink::hex(0x000000);
/// Half the size of a knob's picture, with its shadow.
const REACH: f32 = 28.0;
const EDGE: f32 = 16.0;
const CAP: f32 = 12.0;

#[derive(Clone, Copy, PartialEq)]
pub enum Finish {
    /// Black plastic, the usual one.
    Black,
    /// Black with a turned aluminium top.
    Metal,
    /// The same, with its scale starting in the middle.
    Centred,
    /// No material at all: an arc in this colour.
    Flat(Ink),
}

/// Pictures of the knobs without their pointers.
pub struct Knobs {
    pub scale: f32,
    pictures: [Pixmap; 2],
}

impl Knobs {
    pub fn new(scale: f32, fonts: &Fonts) -> Option<Self> {
        let draw = |finish| {
            let px = (REACH * 2.0 * scale).ceil() as u32;
            let mut pm = Pixmap::new(px, px)?;
            body(&mut Canvas { pm: &mut pm, scale, fonts }, finish);
            Some(pm)
        };
        Some(Self { scale, pictures: [draw(Finish::Black)?, draw(Finish::Metal)?] })
    }

    /// Draws a knob at `value`. `from` is the value its scale starts at.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, c: &mut Canvas, x: f32, y: f32, finish: Finish, value: f32, from: f32, live: bool, state: Touch) {
        if let Finish::Flat(ink) = finish {
            return arc_knob(c, x, y, ink, value, from, live, state);
        }
        const MARKS: i32 = 10;
        let dim = if live { 1.0 } else { 0.35 };
        let (lo, hi) = (from.min(value), from.max(value));
        for i in 0..=MARKS {
            let v = i as f32 / MARKS as f32;
            let (s, k) = (A0 + SWEEP * v).sin_cos();
            let lit = live && hi - lo > 0.004 && v >= lo - 0.004 && v <= hi + 0.004;
            let ink = match (lit, state) {
                (true, Touch::Held) => theme::ACCENT_HI,
                (true, _) => theme::TEXT_HI,
                _ => theme::TEXT_DIM.alpha(0.75 * dim),
            };
            let long = if i % 5 == 0 { 3.6 } else { 2.4 };
            c.line(x + k * 19.0, y + s * 19.0, x + k * (19.0 + long), y + s * (19.0 + long), 1.3, ink);
        }
        let at = |v: f32| ((v - REACH) * self.scale).round() as i32;
        let paint = PixmapPaint { opacity: if live { 1.0 } else { 0.45 }, ..PixmapPaint::default() };
        c.pm.draw_pixmap(at(x), at(y), self.pictures[(finish != Finish::Black) as usize].as_ref(), &paint, Transform::identity(), None);
        if state != Touch::None {
            c.circle(x, y, EDGE, WHITE.alpha(0.07));
        }
        // The pointer is a groove filled with paint.
        let (s, k) = (A0 + SWEEP * value).sin_cos();
        let (near, far) = (5.0, EDGE - 1.8);
        c.line(x + k * near, y + s * near + 0.8, x + k * far, y + s * far + 0.8, 2.6, BLACK.alpha(0.5 * dim));
        let paint = if finish != Finish::Black { Ink::hex(0x1a1a1a) } else { Ink::hex(0xf2efe6) };
        c.line(x + k * near, y + s * near, x + k * (CAP - 1.0), y + s * (CAP - 1.0), 2.0, paint.alpha(dim));
        c.line(x + k * (CAP + 1.0), y + s * (CAP + 1.0), x + k * far, y + s * far, 2.0, Ink::hex(0xf2efe6).alpha(dim));
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Touch {
    None,
    Hover,
    Held,
}

#[allow(clippy::too_many_arguments)]
fn arc_knob(c: &mut Canvas, x: f32, y: f32, ink: Ink, value: f32, from: f32, live: bool, state: Touch) {
    const R: f32 = 19.5;
    let dim = if live { 1.0 } else { 0.35 };
    let at = |v: f32| A0 + SWEEP * v;
    c.arc(x, y, R, at(0.0), at(1.0), 3.4, BLACK.alpha(0.75));
    c.arc(x, y + 0.7, R + 1.4, at(0.0), at(1.0), 0.7, WHITE.alpha(0.07));
    let (lo, hi) = (from.min(value), from.max(value));
    if hi - lo > 0.004 {
        let ink = if live { ink } else { Ink::hex(0x5c5c5c) };
        if live {
            c.arc(x, y, R, at(lo), at(hi), 6.5, ink.alpha(if state == Touch::None { 0.12 } else { 0.28 }));
        }
        c.arc(x, y, R, at(lo), at(hi), 2.2, ink);
    }
    // A soft shadow, the skirt, the cap and light on its upper edge.
    if let Some(p) = PathBuilder::from_circle(x, y + 4.0, 19.0) {
        c.fill_with(&p, radial(x, y + 4.0, 19.0, &[(0.0, BLACK.alpha(0.7)), (0.72, BLACK.alpha(0.5)), (1.0, BLACK.alpha(0.0))], 1.0), None);
    }
    let light = match state {
        Touch::None => 0.0,
        _ => 0.08,
    };
    let tone = |v: u32| Ink::hex(v).mix(WHITE, light).mix(Ink::hex(0x202020), if live { 0.0 } else { 0.5 });
    disc(c, x, y, 15.2, Ink::hex(0x0a0a0a), Ink::hex(0x050505));
    disc(c, x, y, 14.6, tone(0x5a5a5a), tone(0x1b1b1b));
    disc(c, x, y + 0.4, 13.4, tone(0x3c3c3c), tone(0x232323));
    disc(c, x, y, 9.6, tone(0x2b2b2b), tone(0x353535));
    let (s, k) = at(value).sin_cos();
    c.line(x + k * 5.0, y + s * 5.0, x + k * 13.0, y + s * 13.0, 2.2, WHITE.alpha(0.95 * dim));
}

/// A field sunk into the surface.
pub fn field(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32) {
    c.round(x, y + 1.0, w, h, 2.5, WHITE.alpha(0.09));
    let Some(p) = rounded(x, y, w, h, 2.5) else { return };
    c.fill_with(&p, linear(x, y, x, y + h, &[(0.0, Ink::hex(0x060606)), (0.3, Ink::hex(0x0e0e0e)), (1.0, Ink::hex(0x131313))]), None);
    c.outline(x + 0.4, y + 0.4, w - 0.8, h - 0.8, 2.2, 0.8, BLACK.alpha(0.8));
}

fn disc(c: &mut Canvas, x: f32, y: f32, r: f32, top: Ink, bottom: Ink) {
    if let Some(p) = PathBuilder::from_circle(x, y, r) {
        c.fill_with(&p, linear(x - r * 0.35, y - r, x + r * 0.35, y + r, &[(0.0, top), (1.0, bottom)]), None);
    }
}

fn body(c: &mut Canvas, finish: Finish) {
    let m = REACH;
    if let Some(p) = PathBuilder::from_circle(m, m + 4.0, 22.0) {
        c.fill_with(&p, radial(m, m + 4.0, 22.0, &[(0.0, BLACK.alpha(0.75)), (0.62, BLACK.alpha(0.6)), (1.0, BLACK.alpha(0.0))], 1.0), None);
    }
    disc(c, m, m, EDGE + 0.7, Ink::hex(0x050505), Ink::hex(0x000000));
    disc(c, m, m, EDGE, Ink::hex(0x505050), Ink::hex(0x0e0e0e));
    // Grip: grooves around the edge, which catch the light at the top.
    const GROOVES: usize = 36;
    for i in 0..GROOVES {
        let a = TAU * i as f32 / GROOVES as f32;
        let (s, k) = a.sin_cos();
        let (r0, r1) = (CAP + 1.0, EDGE - 0.3);
        c.line(m + k * r0, m + s * r0, m + k * r1, m + s * r1, 0.9, BLACK.alpha(0.5));
        let (s2, k2) = (a + 0.075).sin_cos();
        c.line(m + k2 * r0, m + s2 * r0, m + k2 * r1, m + s2 * r1, 0.6, WHITE.alpha(0.03 + 0.2 * (-s2).max(0.0)));
    }
    c.circle(m, m + 0.7, CAP + 0.9, BLACK.alpha(0.55));
    match finish {
        Finish::Black => {
            disc(c, m, m, CAP, Ink::hex(0x5c5c5c), Ink::hex(0x161616));
            disc(c, m, m, CAP - 0.9, Ink::hex(0x3b3b3b), Ink::hex(0x222222));
            // The top is slightly hollow, so its light is turned around.
            disc(c, m, m, CAP - 3.6, Ink::hex(0x232323), Ink::hex(0x333333));
        }
        _ => {
            disc(c, m, m, CAP, Ink::hex(0xf4f4f4), Ink::hex(0x5a5a5a));
            // Turned metal shines in two opposite pairs of rays.
            const RAYS: usize = 96;
            for i in 0..RAYS {
                let (a, b) = (TAU * i as f32 / RAYS as f32, TAU * (i as f32 + 1.4) / RAYS as f32);
                let shine = 0.5 + 0.5 * (2.0 * (a + PI * 0.3)).cos();
                let fine = (i * 37 % 11) as f32 / 11.0 * 0.05;
                let v = (118.0 + 108.0 * shine.powi(3) + 255.0 * fine) as u8;
                let r = CAP - 0.9;
                let mut p = PathBuilder::new();
                p.move_to(m, m);
                p.line_to(m + r * a.cos(), m + r * a.sin());
                p.line_to(m + r * b.cos(), m + r * b.sin());
                p.close();
                if let Some(p) = p.finish() {
                    c.fill(&p, Ink(v, v, v, 1.0));
                }
            }
        }
    }
}

/// A metal plate screwed to the front.
pub fn plate(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32) {
    const R: f32 = 5.0;
    c.round(x, y + 1.5, w, h, R, BLACK.alpha(0.7));
    let Some(p) = rounded(x, y, w, h, R) else { return };
    c.fill_with(&p, linear(x, y, x, y + h, &[(0.0, Ink::hex(0x2c2c2c)), (0.5, Ink::hex(0x222222)), (1.0, Ink::hex(0x1a1a1a))]), None);
    // Brushed along its length.
    let mut seed = (x * 7.0 + y * 13.0) as u32 | 1;
    let mut ly = y + 2.0;
    while ly < y + h - 2.0 {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let ink = if seed & 1 == 0 { WHITE } else { BLACK };
        c.rect(x + 1.5, ly, w - 3.0, 0.6, ink.alpha((seed >> 8 & 255) as f32 / 255.0 * 0.045));
        ly += 0.8;
    }
    c.outline(x + 0.5, y + 0.5, w - 1.0, h - 1.0, R, 1.0, BLACK.alpha(0.55));
    c.line(x + R, y + 1.2, x + w - R, y + 1.2, 0.8, WHITE.alpha(0.16));
    for (sx, sy, turn) in [(x + 8.0, y + 8.0, 0.5), (x + w - 8.0, y + 8.0, 2.1), (x + 8.0, y + h - 8.0, 1.3), (x + w - 8.0, y + h - 8.0, 2.8)] {
        c.circle(sx, sy + 0.6, 3.5, BLACK.alpha(0.6));
        disc(c, sx, sy, 3.0, Ink::hex(0x8a8a8a), Ink::hex(0x3a3a3a));
        let (s, k) = f32::sin_cos(turn);
        c.line(sx - k * 1.9, sy - s * 1.9, sx + k * 1.9, sy + s * 1.9, 0.9, Ink::hex(0x161616));
    }
}

/// A slide switch in the slot from `top` to `bottom`, its lever at `at`.
pub fn switch(c: &mut Canvas, x: f32, top: f32, bottom: f32, at: f32, live: bool, hot: bool) {
    c.round(x - 4.0, top, 8.0, bottom - top, 4.0, Ink::hex(0x080808));
    c.outline(x - 4.0, top + 0.6, 8.0, bottom - top, 4.0, 0.8, WHITE.alpha(0.1));
    let dim = if live { 1.0 } else { 0.4 };
    c.round(x - 6.0, at - 4.0, 12.0, 10.5, 2.5, BLACK.alpha(0.6 * dim));
    let Some(p) = rounded(x - 6.0, at - 5.0, 12.0, 10.0, 2.2) else { return };
    let light = if hot { 0.12 } else { 0.0 };
    let tone = |v: u32| Ink::hex(v).mix(WHITE, light).alpha(dim);
    c.fill_with(&p, linear(x, at - 5.0, x, at + 5.0, &[(0.0, tone(0xe2e2e2)), (0.45, tone(0x9c9c9c)), (1.0, tone(0x5e5e5e))]), None);
    for d in [-1.8, 0.0, 1.8] {
        c.line(x - 3.6, at + d, x + 3.6, at + d, 0.7, BLACK.alpha(0.45 * dim));
    }
}

/// The glass of a small display, sunk into the front.
pub fn glass(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, r: f32) {
    c.round(x - 1.0, y - 1.0, w + 2.0, h + 2.4, r + 1.0, BLACK.alpha(0.6));
    c.outline(x - 0.5, y, w + 1.0, h + 0.8, r, 0.9, WHITE.alpha(0.12));
    let Some(p) = rounded(x, y, w, h, r) else { return };
    c.fill_with(&p, linear(x, y, x, y + h, &[(0.0, Ink::hex(0x060606)), (1.0, Ink::hex(0x131313))]), None);
    c.round(x + 1.5, y + 1.2, w - 3.0, h * 0.4, r - 1.0, WHITE.alpha(0.035));
}

/// A push button with an arrow pointing left (-1) or right (1).
pub fn push(c: &mut Canvas, [x, y, w, h]: [f32; 4], dir: i32, live: bool, hot: bool) {
    c.round(x, y + 1.4, w, h, 3.5, BLACK.alpha(0.7));
    let Some(p) = rounded(x, y, w, h, 3.5) else { return };
    let light = if hot { 0.14 } else { 0.0 };
    c.fill_with(&p, linear(x, y, x, y + h, &[(0.0, Ink::hex(0x4a4a4a).mix(WHITE, light)), (1.0, Ink::hex(0x292929).mix(WHITE, light))]), None);
    c.line(x + 3.0, y + 0.8, x + w - 3.0, y + 0.8, 0.7, WHITE.alpha(0.22));
    let (cx, cy, s) = (x + w * 0.5, y + h * 0.5, dir as f32 * 1.8);
    let ink = if live { theme::TEXT_HI } else { theme::TEXT_SUB };
    c.line(cx - s, cy - 3.2, cx + s, cy, 1.4, ink);
    c.line(cx + s, cy, cx - s, cy + 3.2, 1.4, ink);
}

/// A row of lights showing a level from 0 to 1.
pub fn lights(c: &mut Canvas, x: f32, y: f32, w: f32, level: f32, over: bool) {
    const COUNT: usize = 27;
    let step = w / COUNT as f32;
    for i in 0..COUNT {
        let t = i as f32 / COUNT as f32;
        let on = t < level && level > 0.015;
        let color = match i {
            25.. => Ink::hex(0xe0655c),
            20.. => Ink::hex(0xe3b35a),
            _ => Ink::hex(0xdedede),
        };
        let ink = if on || (over && i == COUNT - 1) { color } else { color.alpha(0.12) };
        c.rect(x + step * i as f32, y, step - 1.6, 4.0, ink);
    }
}

/// The Ghostnote mark, `h` high, its left edge at `x` and its middle at `y`. Returns its width.
pub fn ghost(c: &mut Canvas, x: f32, y: f32, h: f32, ink: Ink) -> f32 {
    // Drawn on the logo's own 512 pixel grid, where it spans 27..485 by 30..480.
    let k = h / 450.0;
    let at = |px: f32, py: f32| (x + (px - 27.0) * k, y + (py - 255.0) * k);
    let mut p = PathBuilder::new();
    let (sx, sy) = at(257.0, 30.0);
    p.move_to(sx, sy);
    let mut curve = |a: [f32; 6]| {
        let ((ax, ay), (bx, by), (cx, cy)) = (at(a[0], a[1]), at(a[2], a[3]), at(a[4], a[5]));
        p.cubic_to(ax, ay, bx, by, cx, cy);
    };
    // A straight line is a curve whose handles are its ends.
    for a in [
        [355.0, 30.0, 438.0, 100.0, 457.0, 192.0],
        [469.0, 262.0, 470.0, 330.0, 483.0, 398.0],
        [491.0, 448.0, 455.0, 480.0, 421.0, 479.0],
        [398.0, 477.0, 380.0, 470.0, 354.0, 470.0],
        [350.0, 470.0, 348.0, 468.0, 348.0, 464.0],
        [348.0, 464.0, 348.0, 369.0, 348.0, 369.0],
        [348.0, 365.0, 350.0, 363.0, 354.0, 363.0],
        [366.0, 361.0, 377.0, 350.0, 377.0, 330.0],
        [377.0, 330.0, 377.0, 212.0, 377.0, 212.0],
        [377.0, 189.0, 356.0, 171.0, 330.0, 171.0],
        [305.0, 171.0, 284.0, 189.0, 284.0, 212.0],
        [284.0, 212.0, 285.0, 330.0, 285.0, 330.0],
        [285.0, 350.0, 296.0, 362.0, 308.0, 363.0],
        [311.0, 364.0, 313.0, 366.0, 313.0, 369.0],
        [313.0, 369.0, 313.0, 464.0, 313.0, 464.0],
        [313.0, 468.0, 311.0, 470.0, 307.0, 470.0],
        [280.0, 470.0, 260.0, 480.0, 232.0, 480.0],
        [212.0, 480.0, 200.0, 478.0, 200.0, 466.0],
        [200.0, 466.0, 200.0, 369.0, 200.0, 369.0],
        [200.0, 365.0, 202.0, 363.0, 205.0, 363.0],
        [217.0, 361.0, 228.0, 350.0, 228.0, 330.0],
        [228.0, 330.0, 229.0, 212.0, 229.0, 212.0],
        [229.0, 189.0, 208.0, 171.0, 182.0, 171.0],
        [156.0, 171.0, 135.0, 189.0, 135.0, 212.0],
        [135.0, 212.0, 135.0, 330.0, 135.0, 330.0],
        [135.0, 350.0, 147.0, 361.0, 159.0, 363.0],
        [163.0, 364.0, 165.0, 366.0, 165.0, 369.0],
        [165.0, 369.0, 165.0, 464.0, 165.0, 464.0],
        [165.0, 468.0, 163.0, 470.0, 159.0, 470.0],
        [133.0, 470.0, 115.0, 479.0, 90.0, 479.0],
        [50.0, 479.0, 20.0, 450.0, 29.0, 398.0],
        [43.0, 330.0, 42.0, 262.0, 54.0, 192.0],
        [74.0, 100.0, 160.0, 30.0, 257.0, 30.0],
    ] {
        curve(a);
    }
    p.close();
    if let Some(p) = p.finish() {
        c.fill(&p, ink);
    }
    458.0 * k
}
