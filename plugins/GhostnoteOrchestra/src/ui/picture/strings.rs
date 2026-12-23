//! The violin and its larger relatives, to scale, so a finger is where the note is.

use ghostnote_kit::ui::paint::*;
use tiny_skia::PathBuilder;

use super::pen::*;

pub struct Bowed {
    pub open: [u8; 4],
    pub nut: f32,
    pub bridge: f32,
    /// Where the body starts and ends, and half its width above, at the waist and below.
    body: (f32, f32),
    wide: [f32; 3],
    /// Shoulders that fall away from the neck, as on a double bass.
    sloped: bool,
    varnish: [Ink; 3],
}

pub const BOWED: [Bowed; 4] = [
    Bowed {
        open: [55, 62, 69, 76],
        nut: -196.0,
        bridge: 106.0,
        body: (-76.0, 256.0),
        wide: [66.0, 45.0, 84.0],
        sloped: false,
        varnish: [Ink::hex(0xe0893a), Ink::hex(0xb5531d), Ink::hex(0x4f1a08)],
    },
    Bowed {
        open: [48, 55, 62, 69],
        nut: -206.0,
        bridge: 112.0,
        body: (-84.0, 274.0),
        wide: [68.0, 47.0, 86.0],
        sloped: false,
        varnish: [Ink::hex(0xc26a30), Ink::hex(0x8a3a1a), Ink::hex(0x381006)],
    },
    Bowed {
        open: [36, 43, 50, 57],
        nut: -204.0,
        bridge: 92.0,
        body: (-78.0, 238.0),
        wide: [67.0, 46.0, 87.0],
        sloped: false,
        varnish: [Ink::hex(0xd07a34), Ink::hex(0x9c4519), Ink::hex(0x431507)],
    },
    Bowed {
        open: [28, 33, 38, 43],
        nut: -212.0,
        bridge: 84.0,
        body: (-96.0, 236.0),
        wide: [60.0, 46.0, 87.0],
        sloped: true,
        varnish: [Ink::hex(0xa8703a), Ink::hex(0x71401d), Ink::hex(0x2b1408)],
    },
];

impl Bowed {
    /// Height of a string at `x`; the lowest string is at the bottom, as in tablature.
    pub fn y(&self, string: usize, x: f32) -> f32 {
        let t = (x - self.nut) / (self.bridge - self.nut);
        (22.0 + 14.0 * t) * (0.5 - string as f32 / 3.0)
    }

    /// Where a finger is, so many semitones above the open string.
    pub fn x(&self, semitones: f32) -> f32 {
        self.nut + (self.bridge - self.nut) * (1.0 - 2f32.powf(-semitones / 12.0))
    }

    /// The string and finger for each note: the highest string that is free and has it.
    pub fn fingers(&self, notes: &[u8]) -> Vec<(usize, u8, u8)> {
        let mut free = [true; 4];
        let mut out = Vec::new();
        for &n in notes.iter().rev() {
            // What is below the lowest string is played on it: basses may have a fifth.
            let string = (0..4).rev().find(|&s| free[s] && self.open[s] <= n).or(free[0].then_some(0));
            if let Some(s) = string {
                free[s] = false;
                out.push((s, n.saturating_sub(self.open[s]), n));
            }
        }
        out
    }

    /// The note under a point on the strings.
    pub fn note(&self, x: f32, y: f32) -> Option<u8> {
        if !(self.nut - 24.0..self.bridge + 6.0).contains(&x) {
            return None;
        }
        let s = (0..4).min_by(|a, b| (self.y(*a, x) - y).abs().total_cmp(&(self.y(*b, x) - y).abs()))?;
        if (self.y(s, x) - y).abs() > 7.0 {
            return None;
        }
        let up = if x <= self.nut { 0 } else { (0..=24).min_by(|a, b| (self.x(*a as f32) - x).abs().total_cmp(&(self.x(*b as f32) - x).abs()))? };
        Some(self.open[s] + up)
    }

    /// The end of the fingerboard.
    fn board(&self) -> f32 {
        self.nut + (self.bridge - self.nut) * 0.83
    }

    fn outline(&self) -> Option<tiny_skia::Path> {
        let (x0, x1) = self.body;
        let [u, w, l] = self.wide;
        let x = |t: f32| x0 + (x1 - x0) * t;
        let first = if self.sloped { ((x(0.03), 16.0), (x(0.07), u)) } else { ((x(-0.005), u * 0.62), (x(0.05), u)) };
        let half = [
            (first.0, first.1, (x(0.2), u)),
            ((x(0.29), u), (x(0.34), u * 0.94), (x(0.372), u * 0.86)),
            ((x(0.4), w * 1.02), (x(0.52), w * 0.94), (x(0.592), l * 0.83)),
            ((x(0.63), l * 0.97), (x(0.7), l), (x(0.77), l)),
            ((x(0.93), l), (x(1.0), l * 0.55), (x(1.0), 0.0)),
        ];
        let mut p = PathBuilder::new();
        p.move_to(x0, -9.0);
        for (a, b, to) in half {
            p.cubic_to(a.0, -a.1, b.0, -b.1, to.0, -to.1);
        }
        for i in (0..half.len()).rev() {
            let (a, b, _) = half[i];
            let to = if i == 0 { (x0, 9.0) } else { half[i - 1].2 };
            p.cubic_to(b.0, b.1, a.0, a.1, to.0, to.1);
        }
        p.close();
        p.finish()
    }

    pub fn draw(&self, p: &mut Pen) {
        let (x0, x1) = self.body;
        let len = x1 - x0;
        let body = self.outline();
        p.stroke(body.clone(), 12.0, Ink(0, 0, 0, 0.16));
        p.stroke(body.clone(), 6.0, Ink(0, 0, 0, 0.3));
        let [light, mid, dark] = self.varnish;
        p.glow(body.clone(), x0 + len * 0.52, -14.0, len * 0.56, &[(0.0, light), (0.55, mid), (1.0, dark)]);
        // The grain of the spruce, inside the outline.
        for i in -20..=20 {
            let y = i as f32 * 4.1;
            let edge = |t: f32| self.half_at(t) - 5.0;
            let mut t = 0.03;
            while t < 0.97 {
                if y.abs() < edge(t) && y.abs() < edge(t + 0.03) {
                    let x = x0 + len * t;
                    p.line(x, y, x + len * 0.03, y, 0.7, Ink(40, 14, 4, if i % 3 == 0 { 0.16 } else { 0.08 }));
                }
                t += 0.03;
            }
        }
        p.stroke(body.clone(), 3.4, dark);
        p.stroke(body, 0.9, light.alpha(0.55));
        for side in [-1.0f32, 1.0] {
            let (x, y) = (self.bridge, side * self.wide[1] * 0.74);
            let s = |v: f32| y + side * v;
            p.stroke(svg(&format!("M {} {} C {} {} {} {} {} {}", x - 27.0, s(-9.0), x - 12.0, s(-13.0), x + 10.0, s(16.0), x + 27.0, s(8.0))), 3.6, Ink::hex(0x0c0503));
            p.circle(x - 27.0, s(-5.6), 4.0, Ink::hex(0x0c0503));
            p.circle(x + 27.0, s(4.0), 4.8, Ink::hex(0x0c0503));
        }
        if self.nut > -200.0 || self.open[0] == 48 {
            p.shade(svg(&format!("M {} 14 C {} 10 {} 66 {} 60 C {} 54 {} 22 {} 14 Z", x1 - 48.0, x1 - 88.0, x1 - 66.0, x1 - 22.0, x1 + 2.0, x1 + 2.0, x1 - 10.0)), (x1, 10.0), (x1 - 30.0, 64.0), &[(0.0, Ink::hex(0x3a3532)), (1.0, Ink::hex(0x0b0a0a))]);
        } else {
            p.to(x1, 0.0, 1.0, 0.0).lathe(&[(0.0, 7.0), (14.0, 5.0), (15.0, 2.4), (130.0, 2.0), (140.0, 0.4)], SILVER);
        }
        self.neck(p);
    }

    /// Half the width of the body, `t` of the way along it. Near enough for the grain.
    fn half_at(&self, t: f32) -> f32 {
        let [u, w, l] = self.wide;
        if t < 0.2 {
            u * (1.0 - ((0.2 - t) / 0.2).powi(if self.sloped { 1 } else { 3 }))
        } else if t < 0.36 {
            u * 0.86
        } else if t < 0.6 {
            w * 0.95
        } else if t < 0.78 {
            l * 0.93
        } else {
            l * (1.0 - ((t - 0.78) / 0.23).powi(2)).max(0.0).sqrt()
        }
    }

    fn neck(&self, p: &mut Pen) {
        let wood = Tone(self.varnish[2], self.varnish[1], self.varnish[0]);
        let (nut, end) = (self.nut, self.board());
        // Peg box, pegs and scroll.
        p.lathe_at(nut, &[(-74.0, 7.0), (-60.0, 11.0), (-30.0, 13.0), (0.0, 13.0), (self.body.0 - nut + 6.0, 15.0)], wood);
        for (i, side) in [-1.0f32, 1.0, -1.0, 1.0].into_iter().enumerate() {
            let x = nut - 14.0 - 14.0 * i as f32;
            if self.sloped {
                p.line(x, 0.0, x, side * 24.0, 3.0, SILVER.1);
                p.fill(ellipse(x, side * 28.0, 7.0, 5.0), GOLD.1);
                p.fill(ellipse(x - 1.0, side * 28.0 - 1.4, 4.0, 2.0), GOLD.2);
            } else {
                p.line(x, 0.0, x, side * 24.0, 3.6, Ink::hex(0x17110f));
                p.fill(ellipse(x, side * 29.0, 5.4, 7.0), Ink::hex(0x1f1816));
                p.fill(ellipse(x - 1.4, side * 29.0 - 1.5, 1.6, 4.0), Ink(255, 255, 255, 0.2));
            }
        }
        p.round(nut - 62.0, -6.0, 58.0, 12.0, 4.0, Ink::hex(0x120906));
        for (r, ink) in [(17.0, wood.0), (15.5, wood.1), (10.5, wood.0), (9.0, wood.1), (4.6, wood.0), (3.4, wood.2)] {
            p.circle(nut - 80.0, 0.0, r, ink);
        }
        // Fingerboard, with the shine of ebony.
        let board = |grow: f32, dy: f32| {
            svg(&format!("M {nut} {} L {end} {} Q {} 0 {end} {} L {nut} {} Z", -15.0 - grow + dy, -20.5 - grow + dy, end + 6.0, 20.5 + grow + dy, 15.0 + grow + dy))
        };
        p.fill(board(1.0, 4.0), Ink(0, 0, 0, 0.45));
        p.shade(board(0.0, 0.0), (0.0, -20.0), (0.0, 20.0), &[(0.0, Ink::hex(0x0b0a0a)), (0.3, Ink::hex(0x39332f)), (0.6, Ink::hex(0x1b1715)), (1.0, Ink::hex(0x080707))]);
        p.round(nut - 3.0, -15.0, 5.0, 30.0, 1.5, Ink::hex(0xe9e4d6));
        // Tailpiece and bridge.
        let (from, to) = (self.bridge + 38.0, self.body.1 - 14.0);
        p.fill(svg(&format!("M {from} -17 L {to} -8 L {to} 12 L {from} 22 Z")), Ink(0, 0, 0, 0.4));
        p.shade(svg(&format!("M {from} -20 Q {} 0 {from} 20 L {to} 9 Q {} 0 {to} -9 Z", from - 7.0, to + 4.0)), (0.0, -20.0), (0.0, 20.0), &[(0.0, Ink::hex(0x4a423e)), (0.4, Ink::hex(0x211c1a)), (1.0, Ink::hex(0x070606))]);
        p.line(to, 0.0, self.body.1, 0.0, 3.0, Ink::hex(0x0a0807));
        let b = self.bridge;
        p.round(b - 3.0, -25.0, 10.0, 54.0, 3.0, Ink(0, 0, 0, 0.4));
        p.shade(rounded(b - 4.0, -27.0, 8.0, 54.0, 3.0), (b - 4.0, 0.0), (b + 4.0, 0.0), &[(0.0, Ink::hex(0xf0cf95)), (1.0, Ink::hex(0xa87839))]);
        for s in 0..4 {
            p.line(b, self.y(s, b), from + 5.0, self.y(s, b) * 1.05, 1.3, Ink::hex(0xb9b2a3));
        }
    }

    /// The four strings where they are played, for a picture that doesn't move.
    pub fn strings(&self, p: &mut Pen) {
        for s in 0..4 {
            p.line(self.nut - 14.0 - 14.0 * s as f32, 0.0, self.nut, self.y(s, self.nut), 1.0, self.look(s).1);
            p.line(self.nut, self.y(s, self.nut), self.bridge, self.y(s, self.bridge), self.look(s).0, self.look(s).1);
        }
    }

    pub fn look(&self, s: usize) -> (f32, Ink) {
        let thick = if self.sloped { 1.25 } else { 1.0 };
        ((2.3 - 0.4 * s as f32) * thick, if s == 3 { Ink::hex(0xe2e2e0) } else { Ink::hex(0xc2bcae) })
    }

    /// The bow across the strings, `by` further to the side.
    pub fn bow(&self, p: &mut Pen, by: f32, reach: f32) {
        let x = self.bridge - 24.0;
        let frog = (52.0 + by).min(reach - 24.0);
        p.line(x + 3.0, -reach, x + 3.0, reach, 7.0, Ink(0, 0, 0, 0.28));
        p.line(x, -reach, x, frog, 4.6, Ink::hex(0xe9e2cf));
        p.line(x - 1.0, -reach, x - 1.0, frog, 0.7, Ink::hex(0xbdb49c));
        p.line(x + 7.0, -reach, x + 7.0, reach, 3.6, Ink::hex(0x4a1c0c));
        p.line(x + 6.2, -reach, x + 6.2, reach, 1.0, Ink::hex(0xb8653a));
        p.shade(rounded(x - 4.0, frog, 14.0, 24.0, 2.0), (x - 4.0, 0.0), (x + 10.0, 0.0), &[(0.0, Ink::hex(0x0c0b0b)), (0.5, Ink::hex(0x3a3634)), (1.0, Ink::hex(0x0c0b0b))]);
        p.circle(x + 2.0, frog + 12.0, 3.2, Ink::hex(0xd9e2e0));
    }
}

impl Pen<'_, '_> {
    /// [`lathe`](Pen::lathe), its points counted from `x`.
    pub fn lathe_at(&mut self, x: f32, profile: &[(f32, f32)], tone: Tone) {
        self.to(x, 0.0, 1.0, 0.0).lathe(profile, tone);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_plays_the_note_whose_finger_is_drawn_there() {
        for b in &BOWED {
            for s in 0..4 {
                for up in 0..=12 {
                    let x = if up == 0 { b.nut - 10.0 } else { b.x(up as f32) };
                    assert_eq!(b.note(x, b.y(s, x)), Some(b.open[s] + up));
                }
            }
            let chord = [b.open[0], b.open[1] + 2, b.open[2] + 2, b.open[3]];
            let mut strings: Vec<_> = b.fingers(&chord).iter().map(|f| f.0).collect();
            strings.sort_unstable();
            assert_eq!(strings, [0, 1, 2, 3]);
        }
    }
}
