//! A canvas with its own place, size and angle, so an instrument is drawn once and used in any size.

use std::f32::consts::TAU;

use ghostnote_kit::ui::paint::*;
use tiny_skia::{Mask, Path, PathBuilder, Point, Shader, Transform};

/// A material: in the shadow, in the light, and where it shines.
#[derive(Clone, Copy)]
pub struct Tone(pub Ink, pub Ink, pub Ink);

impl Tone {
    pub const fn hex(dark: u32, mid: u32, light: u32) -> Self {
        Self(Ink::hex(dark), Ink::hex(mid), Ink::hex(light))
    }

    /// From the edge of something round (0) to its shine (1).
    fn at(self, t: f32) -> Ink {
        if t < 0.6 { self.0.mix(self.1, t / 0.6) } else { self.1.mix(self.2, (t - 0.6) / 0.4) }
    }
}

pub const GOLD: Tone = Tone::hex(0x4a2e0c, 0xc08d33, 0xffe9ae);
pub const SILVER: Tone = Tone::hex(0x34373b, 0xa3a7ac, 0xffffff);
pub const BLACKWOOD: Tone = Tone::hex(0x050505, 0x211e1d, 0x6d6764);
pub const MAROON: Tone = Tone::hex(0x1c0705, 0x68241a, 0xcf7a5a);
pub const COPPER: Tone = Tone::hex(0x3a160a, 0xb4643a, 0xffd0a8);
pub const BRONZE: Tone = Tone::hex(0x2c1d0a, 0x9b7433, 0xf3d793);
pub const IVORY: Tone = Tone::hex(0x8d8571, 0xe6dfcb, 0xffffff);
pub const SHADOW: Ink = Ink(0, 0, 0, 0.35);

/// A path in the notation of SVG: `M`, `L`, `C`, `Q` and `Z`, with absolute points.
pub fn svg(d: &str) -> Option<Path> {
    let mut p = PathBuilder::new();
    let mut words = d.split_ascii_whitespace();
    while let Some(op) = words.next() {
        let mut n = || words.next().and_then(|w| w.parse::<f32>().ok()).unwrap_or(0.0);
        match op {
            "M" => p.move_to(n(), n()),
            "L" => p.line_to(n(), n()),
            "Q" => p.quad_to(n(), n(), n(), n()),
            "C" => p.cubic_to(n(), n(), n(), n(), n(), n()),
            _ => p.close(),
        }
    }
    p.finish()
}

pub fn ellipse(x: f32, y: f32, rx: f32, ry: f32) -> Option<Path> {
    PathBuilder::from_circle(0.0, 0.0, 1.0)?.transform(Transform::from_row(rx, 0.0, 0.0, ry, x, y))
}

pub struct Pen<'a, 'b> {
    pub c: &'a mut Canvas<'b>,
    pub clip: Option<&'a Mask>,
    at: Transform,
    size: f32,
}

impl<'a, 'b> Pen<'a, 'b> {
    pub fn new(c: &'a mut Canvas<'b>, clip: Option<&'a Mask>, x: f32, y: f32) -> Self {
        Self { c, clip, at: Transform::from_translate(x, y), size: 1.0 }
    }

    /// The same pen, with its middle at `x`, `y`, `k` times as large and turned by `degrees`.
    pub fn to(&mut self, x: f32, y: f32, k: f32, degrees: f32) -> Pen<'_, 'b> {
        let at = self.at.pre_translate(x, y).pre_concat(Transform::from_rotate(degrees)).pre_scale(k, k);
        Pen { c: &mut *self.c, clip: self.clip, at, size: self.size * k }
    }

    /// Where a point ends up in the window.
    pub fn point(&self, x: f32, y: f32) -> (f32, f32) {
        let mut p = Point::from_xy(x, y);
        self.at.map_point(&mut p);
        (p.x, p.y)
    }

    fn paint(&mut self, path: Option<Path>, shader: Shader<'static>) {
        if let Some(p) = path.and_then(|p| p.transform(self.at)) {
            self.c.fill_with(&p, shader, self.clip);
        }
    }

    pub fn fill(&mut self, path: Option<Path>, ink: Ink) {
        self.paint(path, Shader::SolidColor(ink.color()));
    }

    /// Filled with a gradient from one point to another.
    pub fn shade(&mut self, path: Option<Path>, from: (f32, f32), to: (f32, f32), stops: &[(f32, Ink)]) {
        let (a, b) = (self.point(from.0, from.1), self.point(to.0, to.1));
        self.paint(path, linear(a.0, a.1, b.0, b.1, stops));
    }

    /// Filled with light around a point.
    pub fn glow(&mut self, path: Option<Path>, x: f32, y: f32, r: f32, stops: &[(f32, Ink)]) {
        let (px, py) = self.point(x, y);
        self.paint(path, radial(px, py, r * self.size, stops, 1.0));
    }

    pub fn stroke(&mut self, path: Option<Path>, width: f32, ink: Ink) {
        if let Some(p) = path.and_then(|p| p.transform(self.at)) {
            self.c.stroke_clipped(&p, width * self.size, ink, self.clip);
        }
    }

    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, ink: Ink) {
        let mut p = PathBuilder::new();
        p.move_to(x0, y0);
        p.line_to(x1, y1);
        self.stroke(p.finish(), width, ink);
    }

    pub fn round(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, ink: Ink) {
        self.fill(rounded(x, y, w, h, r), ink);
    }

    pub fn circle(&mut self, x: f32, y: f32, r: f32, ink: Ink) {
        self.fill(ellipse(x, y, r, r), ink);
    }

    /// A round tube along a path.
    pub fn tube(&mut self, d: &str, width: f32, tone: Tone) {
        let path = svg(d);
        self.stroke(path.clone(), width + 1.8, Ink(0, 0, 0, 0.55));
        for i in 0..6 {
            let t = i as f32 / 5.0;
            self.stroke(path.clone(), width * (1.0 - 0.82 * t), tone.at(t));
        }
    }

    /// Something turned on a lathe, lying along x: its radius at each of the points.
    pub fn lathe(&mut self, profile: &[(f32, f32)], tone: Tone) {
        let widest = profile.iter().map(|p| p.1).fold(0.0, f32::max);
        let layers = ((widest * self.size) as usize).clamp(8, 40);
        // How steeply it widens at each point: as from the one before to the one after, unless it
        // turns back there.
        let slope: Vec<f32> = (0..profile.len())
            .map(|i| {
                let rise = |a: usize, b: usize| (profile[b].1 - profile[a].1) / (profile[b].0 - profile[a].0).max(0.01);
                let before = (i > 0).then(|| rise(i - 1, i));
                let after = (i + 1 < profile.len()).then(|| rise(i, i + 1));
                match (before, after) {
                    (Some(a), Some(b)) if a * b > 0.0 => 2.0 * a * b / (a + b),
                    (Some(_), Some(_)) => 0.0,
                    (one, other) => one.or(other).unwrap_or(0.0),
                }
            })
            .collect();
        let outline = |k: f32, up: f32| {
            let mut p = PathBuilder::new();
            for (sign, back) in [(-1.0, false), (1.0, true)] {
                let scale = sign * k - up;
                let mut last: Option<usize> = None;
                for i in 0..profile.len() {
                    let i = if back { profile.len() - 1 - i } else { i };
                    let (x, r) = profile[i];
                    match last {
                        None if !back => p.move_to(x, r * scale),
                        None => p.line_to(x, r * scale),
                        Some(l) => {
                            let (lx, lr) = profile[l];
                            let third = (x - lx) / 3.0;
                            p.cubic_to(lx + third, (lr + slope[l] * third) * scale, x - third, (r - slope[i] * third) * scale, x, r * scale);
                        }
                    }
                    last = Some(i);
                }
            }
            p.close();
            p.finish()
        };
        self.stroke(outline(1.0, 0.0), 1.6, Ink(0, 0, 0, 0.55));
        for i in 0..layers {
            let t = i as f32 / (layers - 1) as f32;
            self.fill(outline(1.0 - 0.9 * t, 0.34 * t), tone.at(t));
        }
    }

    /// A ring around a lathe work at `x`.
    pub fn band(&mut self, x: f32, r: f32, w: f32, tone: Tone) {
        let stops = [(0.0, tone.0), (0.3, tone.2), (0.55, tone.1), (1.0, tone.0)];
        self.shade(rounded(x - w * 0.5, -r, w, r * 2.0, 1.2), (x, -r), (x, r), &stops);
    }

    /// A small cap seen from above, such as the key of a flute.
    pub fn cap(&mut self, x: f32, y: f32, r: f32, tone: Tone) {
        self.circle(x + r * 0.12, y + r * 0.2, r * 1.08, SHADOW);
        self.shade(ellipse(x, y, r, r), (x - r * 0.4, y - r), (x + r * 0.4, y + r), &[(0.0, tone.2), (0.45, tone.1), (1.0, tone.0)]);
        self.shade(ellipse(x, y, r * 0.68, r * 0.68), (x, y - r), (x, y + r), &[(0.0, tone.0.mix(tone.1, 0.6)), (1.0, tone.1.mix(tone.2, 0.45))]);
    }

    /// A round thing seen from the side it shines on, such as a gong or a cymbal, `ry / rx` flat.
    pub fn dish(&mut self, x: f32, y: f32, rx: f32, ry: f32, tone: Tone, grooves: usize) {
        self.fill(ellipse(x + rx * 0.02, y + 4.0, rx, ry), SHADOW);
        self.shade(ellipse(x, y, rx, ry), (x - rx, y - ry), (x + rx, y + ry), &[(0.0, tone.1), (0.28, tone.2.mix(tone.1, 0.35)), (0.5, tone.1), (0.72, tone.1.mix(tone.0, 0.45)), (0.9, tone.1), (1.0, tone.0)]);
        // Metal that was turned shines in two opposite beams.
        for i in 0..40 {
            let a = TAU * i as f32 / 40.0;
            let shine = (0.5 + 0.5 * (2.0 * (a + 0.9)).cos()).powi(5);
            let mut p = PathBuilder::new();
            p.move_to(x, y);
            for b in [a, a + TAU / 40.0] {
                p.line_to(x + rx * 0.97 * b.cos(), y + ry * 0.97 * b.sin());
            }
            p.close();
            self.fill(p.finish(), Ink(255, 246, 214, 0.2 * shine));
        }
        for i in 1..=grooves {
            let t = 0.22 + 0.76 * i as f32 / (grooves + 1) as f32;
            self.stroke(ellipse(x, y, rx * t, ry * t), 0.7, if i % 2 == 0 { Ink(255, 240, 200, 0.1) } else { Ink(0, 0, 0, 0.16) });
        }
        self.stroke(ellipse(x, y, rx, ry), 1.2, tone.2.alpha(0.6));
    }

    /// The skin of a drum in its hoop.
    pub fn skin(&mut self, x: f32, y: f32, rx: f32, ry: f32, hoop: Tone) {
        self.fill(ellipse(x, y + 2.0, rx + 4.0, ry + 3.0), hoop.0);
        self.stroke(ellipse(x, y, rx + 2.0, ry + 1.5), 4.0, hoop.1);
        self.stroke(ellipse(x, y - 1.0, rx + 2.0, ry + 1.5), 1.2, hoop.2);
        self.glow(ellipse(x, y, rx, ry), x - rx * 0.25, y - ry * 0.2, rx * 1.3, &[(0.0, Ink::hex(0xf6f1e4)), (0.6, Ink::hex(0xdcd5c3)), (1.0, Ink::hex(0xa69d88))]);
    }
}
