//! Record sleeves for the presets. Everything about a sleeve follows from the preset's name, so a
//! preset always looks the same and a new one, whoever made it, needs no artwork.

use std::f32::consts::{PI, TAU};

use tiny_skia::{PathBuilder, Pixmap};

use super::paint::*;

/// Side of a sleeve in window units.
pub const SIZE: f32 = 116.0;

struct Palette {
    ground: Ink,
    colors: [Ink; 3],
    /// Readable on `ground`.
    ink: Ink,
}

const fn palette(ground: u32, a: u32, b: u32, c: u32, ink: u32) -> Palette {
    Palette { ground: Ink::hex(ground), colors: [Ink::hex(a), Ink::hex(b), Ink::hex(c)], ink: Ink::hex(ink) }
}

const PALETTES: [Palette; 12] = [
    palette(0xf1e3c6, 0xd9572b, 0xe9a13b, 0x2f5d62, 0x2a211c),
    palette(0x14213d, 0xfca311, 0xe5e5e5, 0x4a6fa5, 0xf4efe4),
    palette(0xa8261e, 0xf2d7b0, 0x1c1a19, 0xe8833a, 0xfbeedb),
    palette(0x0f4c4a, 0xf0c05a, 0xe7e2d0, 0xd9663b, 0xf3ecd8),
    palette(0xf3c9c5, 0xc8324a, 0x2b2d42, 0xf7ede2, 0x2b2d42),
    palette(0x171717, 0xededed, 0x8c8c8c, 0xc23b22, 0xf2f2f2),
    palette(0x2f4a2e, 0xc9d18b, 0xe8dcb5, 0xb5651d, 0xf0ead2),
    palette(0xa9c9d8, 0x1d3b53, 0xf4f1e8, 0xe2725b, 0x14283a),
    palette(0xd9a02c, 0x3a1f1d, 0xf6e7c1, 0xa63d2f, 0x2b1613),
    palette(0x3b1f3f, 0xe07a5f, 0xf2cc8f, 0x81b29a, 0xf6e9da),
    palette(0xefeadd, 0x1f3a93, 0xe4572e, 0x9fb8d9, 0x17265c),
    palette(0x4a2c20, 0xe6c79c, 0xc96f3b, 0x8fa998, 0xf5e6cf),
];

const MOTIFS: u32 = 10;

/// FNV-1a, stirred once more so that similar names end up far apart. Changing this gives every
/// preset another sleeve.
fn hash(name: &str) -> u32 {
    let h = name.bytes().fold(0x811c_9dc5u32 ^ SALT, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193));
    let h = (h ^ h >> 16).wrapping_mul(0x85eb_ca6b);
    (h ^ h >> 13).wrapping_mul(0xc2b2_ae35) ^ h >> 16
}

/// Picked so that the presets that come with the plugin all differ clearly.
const SALT: u32 = 37642;

/// Colours and artwork of a sleeve.
fn look(name: &str) -> (usize, u32) {
    let h = hash(name);
    ((h % PALETTES.len() as u32) as usize, h / 97 % MOTIFS)
}

struct Dice(u32);

impl Dice {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next()
    }

    fn pick(&mut self, n: usize) -> usize {
        ((self.next() * n as f32) as usize).min(n - 1)
    }
}

/// The sleeve for `name`, `size` window units wide. Small ones leave the title out.
pub fn sleeve(name: &str, size: f32, scale: f32, fonts: &Fonts) -> Option<Pixmap> {
    let px = (size * scale).round().max(1.0) as u32;
    let mut pm = Pixmap::new(px, px)?;
    let (colors, motif) = look(name);
    let p = &PALETTES[colors];
    let mut dice = Dice(hash(name) | 1);
    pm.fill(p.ground.color());
    let c = &mut Canvas { pm: &mut pm, scale: px as f32 / SIZE, fonts };
    let titled = size > SIZE * 0.5;
    // The title gets a band of its own, above or below the picture.
    let below = dice.next() < 0.4;
    let (text, lines) = if titled { title(c, name) } else { (0.0, Vec::new()) };
    let band = if titled { 13.0 + lines.len() as f32 * text * 1.06 } else { 0.0 };
    let top = if below { 0.0 } else { band };
    artwork(c, motif, p, &mut dice, top, SIZE - band);
    if titled {
        let y = if below { SIZE - band } else { 0.0 };
        c.rect(0.0, y, SIZE, band, p.ground);
        for (i, l) in lines.iter().enumerate() {
            c.text(9.0, y + 6.5 + text * (0.5 + 1.06 * i as f32), text, true, Align::Left, p.ink, l);
        }
    }
    print(c, &mut dice);
    Some(pm)
}

/// Breaks a name into lines and finds the size at which they fit: one line for each of two words, up
/// to four lines for longer names.
fn title(c: &Canvas, name: &str) -> (f32, Vec<String>) {
    let room = SIZE - 18.0;
    let words: Vec<&str> = name.split_whitespace().collect();
    if words.len() <= 2 {
        let widest = words.iter().map(|w| c.width(17.0, true, w)).fold(room, f32::max);
        return ((17.0 * room / widest).max(6.0), words.iter().map(|w| w.to_string()).collect());
    }
    let mut size = 17.0;
    loop {
        let mut lines: Vec<String> = Vec::new();
        for w in &words {
            match lines.last_mut() {
                Some(l) if c.width(size, true, &format!("{l} {w}")) <= room => {
                    l.push(' ');
                    l.push_str(w);
                }
                _ => lines.push(w.to_string()),
            }
        }
        let fits = lines.len() <= 4 && lines.len() as f32 * size <= 52.0 && lines.iter().all(|l| c.width(size, true, l) <= room);
        if fits || size <= 6.0 {
            return (size, lines);
        }
        size -= 0.5;
    }
}

/// Fills the strip from `y`, `h` high. May paint past it: the title's band covers that.
fn artwork(c: &mut Canvas, motif: u32, p: &Palette, dice: &mut Dice, y: f32, h: f32) {
    let [a, b, d] = p.colors;
    let (cx, cy) = (SIZE * 0.5, y + h * 0.5);
    match motif {
        // A low sun behind blinds.
        0 => {
            c.rect(0.0, y, SIZE, h, d);
            let r = h * 0.4;
            c.circle(cx, cy, r, a);
            for i in 0..7 {
                let t = i as f32 / 7.0;
                c.rect(0.0, cy + r * t, SIZE, 1.0 + 4.0 * t, d);
            }
            c.rect(0.0, cy + r, SIZE, h, b);
        }
        // Rings, like the grooves of a record.
        1 => {
            let (x, yy) = (dice.range(0.1, 0.9) * SIZE, y + dice.range(0.2, 0.8) * h);
            let step = dice.range(8.0, 12.0);
            for i in (0..16).rev() {
                c.circle(x, yy, step * (i as f32 + 0.6), [a, p.ground, b, p.ground, d, p.ground][i % 6]);
            }
        }
        // Strings swinging.
        2 => {
            let swing = dice.range(1.5, 3.5);
            let n = 9;
            for i in 0..n {
                let base = y + h * (i as f32 + 0.5) / n as f32;
                let mut path = PathBuilder::new();
                for k in 0..=58 {
                    let x = SIZE * k as f32 / 58.0;
                    let hump = (PI * k as f32 / 58.0).sin().powi(2);
                    let at = base + hump * h * 0.16 * (swing * TAU * x / SIZE + i as f32 * 0.55).sin();
                    if k == 0 { path.move_to(x, at) } else { path.line_to(x, at) }
                }
                if let Some(path) = path.finish() {
                    c.stroke(&path, 3.2, [a, b, d][i % 3]);
                }
            }
        }
        // Tiles with quarter circles.
        3 => {
            let s = SIZE / 5.0;
            let mut ty = y;
            while ty < y + h {
                for i in 0..5 {
                    let x = s * i as f32;
                    let ink = [a, b, d, p.ground];
                    let back = dice.pick(4);
                    c.rect(x, ty, s + 0.5, s + 0.5, ink[back]);
                    let front = ink[(back + 1 + dice.pick(3)) % 4];
                    quarter(c, x, ty, s, dice.pick(4), front);
                }
                ty += s;
            }
        }
        // Hills under a moon.
        4 => {
            c.rect(0.0, y, SIZE, h, d);
            c.circle(dice.range(24.0, SIZE - 24.0), y + h * 0.27, h * 0.14, b);
            for (i, ink) in [b.mix(d, 0.55), a, a.mix(Ink::hex(0), 0.35), p.ground.mix(Ink::hex(0), 0.25)].into_iter().enumerate() {
                let base = y + h * (0.46 + 0.15 * i as f32);
                let (f1, f2, ph) = (dice.range(0.8, 1.5), dice.range(2.0, 3.4), dice.range(0.0, TAU));
                let mut path = PathBuilder::new();
                path.move_to(0.0, y + h + 40.0);
                for k in 0..=40 {
                    let t = k as f32 / 40.0;
                    path.line_to(SIZE * t, base + h * (0.08 * (f1 * TAU * t + ph).sin() + 0.03 * (f2 * TAU * t + ph * 2.0).sin()));
                }
                path.line_to(SIZE, y + h + 40.0);
                path.close();
                if let Some(path) = path.finish() {
                    c.fill(&path, ink);
                }
            }
        }
        // Rays.
        5 => {
            let (x, yy) = (dice.range(0.2, 0.8) * SIZE, y + h * dice.range(0.55, 1.0));
            let n = 14 + dice.pick(3) * 4;
            let turn = dice.next();
            c.rect(0.0, y, SIZE, h, b);
            for i in (0..n).step_by(2) {
                let (s0, k0) = (TAU * (i as f32 + turn) / n as f32).sin_cos();
                let (s1, k1) = (TAU * (i as f32 + 1.0 + turn) / n as f32).sin_cos();
                let mut path = PathBuilder::new();
                path.move_to(x, yy);
                path.line_to(x + 260.0 * k0, yy + 260.0 * s0);
                path.line_to(x + 260.0 * k1, yy + 260.0 * s1);
                path.close();
                if let Some(path) = path.finish() {
                    c.fill(&path, a);
                }
            }
            c.circle(x, yy, 19.0, p.ground);
            c.circle(x, yy, 14.0, d);
        }
        // Slanted stripes.
        6 => {
            let lean = if dice.next() < 0.5 { 1.0 } else { -1.0 } * dice.range(0.5, 1.1);
            let mut x = -SIZE * 1.4;
            let mut i = dice.pick(3);
            while x < SIZE * 2.4 {
                let w = [15.0, 7.0, 4.0][dice.pick(3)];
                let slide = lean * h * 0.5;
                let mut path = PathBuilder::new();
                path.move_to(x - slide, y);
                path.line_to(x + w - slide, y);
                path.line_to(x + w + slide, y + h);
                path.line_to(x + slide, y + h);
                path.close();
                if let Some(path) = path.finish() {
                    c.fill(&path, [a, b, d][i % 3]);
                }
                i += 1;
                x += w + 4.0;
            }
        }
        // Printed dots growing towards one side.
        7 => {
            c.rect(0.0, y, SIZE, h, a);
            let (fx, fy) = (dice.range(0.0, SIZE), y + dice.range(0.0, h));
            let s = 8.3;
            for row in 0..(h / s) as i32 + 2 {
                for col in 0..16 {
                    let x = s * (col as f32 + 0.5 * (row % 2) as f32);
                    let yy = y + s * row as f32;
                    let near = 1.0 - (x - fx).hypot(yy - fy) / 125.0;
                    c.circle(x, yy, (near * 5.6).clamp(0.5, 5.4), if row % 4 == 3 { d } else { p.ground });
                }
            }
        }
        // Big shapes on top of each other.
        8 => {
            c.rect(0.0, y, SIZE, h, p.ground.mix(b, 0.18));
            let left = dice.next() < 0.5;
            let side = |t: f32| if left { t * SIZE } else { (1.0 - t) * SIZE };
            c.circle(side(0.36), cy, h * 0.42, a);
            c.rect(side(0.72) - 15.0, y + h * 0.12, 30.0, h * 0.76, d);
            c.circle(side(0.6), y + h * 0.7, h * 0.18, b);
            c.line(side(0.05), y + h * 0.9, side(0.95), y + h * 0.12, 3.0, p.ink);
        }
        // Columns of sound.
        _ => {
            c.rect(0.0, y, SIZE, h, p.ground.mix(d, 0.16));
            let n = 13;
            let w = (SIZE - 14.0) / n as f32;
            for i in 0..n {
                let bell = 1.0 - ((i as f32 - 6.0) / 8.5).powi(2);
                let tall = h * 0.44 * bell * dice.range(0.35, 1.0);
                c.round(7.0 + w * i as f32, cy - tall, w - 2.4, tall * 2.0, 3.0, [a, b, d][(i / 2) % 3]);
            }
        }
    }
}

/// A quarter of a disc filling a square, round towards one of its corners.
fn quarter(c: &mut Canvas, x: f32, y: f32, s: f32, corner: usize, ink: Ink) {
    let (px, py) = (x + if corner & 1 == 0 { 0.0 } else { s }, y + if corner & 2 == 0 { 0.0 } else { s });
    let (dx, dy) = (if corner & 1 == 0 { s } else { -s }, if corner & 2 == 0 { s } else { -s });
    let k = 0.5523;
    let mut p = PathBuilder::new();
    p.move_to(px, py);
    p.line_to(px + dx, py);
    p.cubic_to(px + dx, py + dy * k, px + dx * k, py + dy, px, py + dy);
    p.close();
    if let Some(p) = p.finish() {
        c.fill(&p, ink);
    }
}

/// Makes it look printed on card: grain, light from above, a worn edge and the fold of the spine.
fn print(c: &mut Canvas, dice: &mut Dice) {
    for px in c.pm.pixels_mut() {
        let grain = 1.0 + (dice.next() - 0.5) * 0.09;
        let tone = |v: u8| (v as f32 * grain).clamp(0.0, 255.0) as u8;
        if let Some(p) = tiny_skia::PremultipliedColorU8::from_rgba(tone(px.red()), tone(px.green()), tone(px.blue()), 255) {
            *px = p;
        }
    }
    let white = Ink::hex(0xffffff);
    let black = Ink::hex(0x000000);
    if let Some(all) = rounded(0.0, 0.0, SIZE, SIZE, 0.0) {
        c.fill_with(&all, linear(0.0, 0.0, SIZE, SIZE, &[(0.0, white.alpha(0.13)), (0.45, white.alpha(0.0)), (1.0, black.alpha(0.2))]), None);
    }
    c.rect(0.0, 0.0, 1.6, SIZE, black.alpha(0.22));
    c.rect(1.6, 0.0, 0.8, SIZE, white.alpha(0.14));
    c.outline(0.4, 0.4, SIZE - 0.8, SIZE - 0.8, 0.0, 0.8, white.alpha(0.14));
}

/// The record in a sleeve, for the preset that is playing.
pub fn record(c: &mut Canvas, x: f32, y: f32, label: Ink) {
    let r = SIZE * 0.5 - 3.0;
    c.circle(x, y + 1.5, r, Ink(0, 0, 0, 0.5));
    c.circle(x, y, r, Ink::hex(0x0b0b0b));
    for i in 0..9 {
        c.ring(x, y, r - 3.0 - 3.6 * i as f32, 0.6, Ink(255, 255, 255, if i % 3 == 0 { 0.13 } else { 0.06 }));
    }
    c.circle(x, y, 17.0, label);
}

/// The strongest colour of a sleeve.
pub fn accent(name: &str) -> Ink {
    PALETTES[look(name).0].colors[0]
}

/// For the tests of the plugins: no two presets get the same sleeve.
pub fn check(about: &'static crate::About) {
    let sounds = about.sounds();
    for (i, a) in sounds.iter().enumerate() {
        for b in &sounds[..i] {
            assert_ne!(look(&a.name), look(&b.name), "{} and {}", a.name, b.name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_always_gives_the_same_sleeve() {
        let draw = |name| sleeve(name, SIZE, 1.0, &Fonts::embedded()).expect("a picture").data().to_vec();
        assert_eq!(draw("Clean Chime"), draw("Clean Chime"));
        assert_ne!(draw("Clean Chime"), draw("Clean Chimes"));
    }
}
