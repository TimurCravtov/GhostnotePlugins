//! What makes the window look the way it does: glowing waves, black glass and keys in one dark
//! piece of metal.

use std::f32::consts::{PI, TAU};

use ghostnote_kit::params::Values;
use ghostnote_kit::ui::paint::*;
use ghostnote_kit::ui::hardware::{led, pane};
use ghostnote_kit::ui::{HEIGHT, WIDTH};
use tiny_skia::{PathBuilder, Pixmap, PixmapPaint, Transform};

use crate::dsp::tables::{FRAMES, POINTS, tables};
use crate::params::{COUNTS, P};

/// Every part has two colours, which run into each other.
pub type Pair = (Ink, Ink);
pub const EMBER: Pair = (Ink::hex(0xffa13d), Ink::hex(0xff4d5e));
pub const REEF: Pair = (Ink::hex(0x2fe0b5), Ink::hex(0x2f9bff));
pub const LIME: Pair = (Ink::hex(0xd6f04a), Ink::hex(0x4fd27a));
pub const ROSE: Pair = (Ink::hex(0xff5d73), Ink::hex(0xff9a5c));
pub const SNOW: Ink = Ink::hex(0xf4f4f4);
const WHITE: Ink = Ink::hex(0xffffff);
const BLACK: Ink = Ink::hex(0x000000);

/// The front, one piece of blasted metal with soft light from above.
pub fn front(c: &mut Canvas) {
    c.rect(0.0, 0.0, WIDTH, HEIGHT, Ink::hex(0x1b1b1b));
    if let Some(p) = rounded(0.0, 0.0, WIDTH, HEIGHT, 0.0) {
        c.fill_with(&p, radial(WIDTH * 0.42, -260.0, 1000.0, &[(0.0, WHITE.alpha(0.17)), (0.55, WHITE.alpha(0.05)), (1.0, WHITE.alpha(0.0))], 1.0), None);
    }
    // Its grain is as fine as the picture allows.
    let mut seed = 0x9E37_79B9u32;
    for pixel in c.pm.data_mut().chunks_exact_mut(4) {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let by = (seed >> 24) as i32 % 7 - 3;
        for v in &mut pixel[..3] {
            *v = (*v as i32 + by).clamp(0, 255) as u8;
        }
    }
}

/// A line milled into the front, across it or down.
pub fn groove(c: &mut Canvas, x: f32, y: f32, length: f32, down: bool) {
    if down {
        c.rect(x, y, 1.0, length, BLACK.alpha(0.75));
        c.rect(x + 1.0, y, 0.6, length, WHITE.alpha(0.09));
    } else {
        c.rect(x, y, length, 1.0, BLACK.alpha(0.75));
        c.rect(x, y + 1.0, length, 0.6, WHITE.alpha(0.09));
    }
}

/// A section of the front. A groove parts it from the next one, a light marks its title.
pub fn section(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, lit: Option<Ink>) {
    if x + w < WIDTH - 13.0 {
        groove(c, x + w + 3.5, y + 6.0, h - 12.0, true);
    }
    if let Some(ink) = lit {
        led(c, x + 9.5, y + 14.0, ink);
    }
}

/// A push button that opens a page. The open one stays down and is lit.
pub fn tab(c: &mut Canvas, [x, y, w, h]: [f32; 4], name: &str, open: bool, hot: bool) {
    const R: f32 = 6.0;
    // The hole it sits in.
    c.round(x - 1.2, y - 1.2, w + 2.4, h + 2.8, R + 1.2, Ink::hex(0x060606));
    c.outline(x - 1.4, y - 0.8, w + 2.8, h + 2.6, R + 1.4, 0.7, WHITE.alpha(0.08));
    let (mid, middle) = (x + w * 0.5, y + h * 0.5);
    if open {
        c.round(x, y, w, h, R, Ink::hex(0x111111));
        if let Some(p) = rounded(x, y, w, h, R) {
            c.fill_with(&p, radial(mid, y + h, w * 0.5, &[(0.0, WHITE.alpha(0.24)), (0.5, WHITE.alpha(0.08)), (1.0, WHITE.alpha(0.02))], 1.0), None);
        }
        for (more, light) in [(3.0, 0.07), (1.4, 0.2)] {
            c.round(mid - 22.0 - more, y + h - 2.8 - more, 44.0 + more * 2.0, 1.8 + more * 2.0, 9.0, SNOW.alpha(light));
        }
        c.round(mid - 22.0, y + h - 2.8, 44.0, 1.8, 0.9, SNOW);
        c.text(mid, middle - 2.0, 11.5, true, Align::Center, theme::TEXT_HI, name);
        return;
    }
    let light = if hot { 0.09 } else { 0.0 };
    let tone = |v: u32| Ink::hex(v).mix(WHITE, light);
    let (Some(edge), Some(top)) = (rounded(x, y, w, h, R), rounded(x + 0.8, y + 0.9, w - 1.6, h - 2.2, R - 0.8)) else { return };
    c.fill_with(&edge, linear(x, y, x, y + h, &[(0.0, tone(0x7c7c7c)), (0.25, tone(0x484848)), (1.0, tone(0x181818))]), None);
    c.fill_with(&top, linear(x, y, x, y + h, &[(0.0, tone(0x3e3e3e)), (1.0, tone(0x2d2d2d))]), None);
    c.text(mid, middle, 11.5, false, Align::Center, if hot { theme::TEXT_HI } else { theme::TEXT }, name);
}

/// Light from a screen on the front around it.
pub fn spill(c: &mut Canvas, [x, y, w, h]: [f32; 4], ink: Ink) {
    const REACH: usize = 16;
    for i in 0..REACH {
        let by = i as f32 + 0.5;
        let light = (1.0 - by / REACH as f32).powi(2) * 0.1;
        c.outline(x - by, y - by, w + by * 2.0, h + by * 2.0, 7.0 + by, 1.1, ink.alpha(light));
    }
}

/// A screen in the front, with a grid of `columns` by `rows`.
fn screen(c: &mut Canvas, [x, y, w, h]: [f32; 4], columns: usize, rows: usize) {
    pane(c, x, y, w, h, 7.0);
    for i in 1..columns {
        for k in 1..rows {
            c.circle(x + w * i as f32 / columns as f32, y + h * k as f32 / rows as f32, 0.6, WHITE.alpha(0.16));
        }
    }
}

/// The screen behind an orb.
pub fn scope(c: &mut Canvas, orb: &Orb) {
    let b = [orb.x - 88.0, orb.y - 92.0, 176.0, 184.0];
    spill(c, b, orb.colors.1);
    screen(c, b, 0, 0);
    for i in 0..4 {
        c.ring(orb.x, orb.y, INNER + (OUTER - INNER) * i as f32 / 3.0, 0.6, WHITE.alpha(0.05));
    }
    for i in 0..12 {
        let (s, k) = (TAU * i as f32 / 12.0).sin_cos();
        c.line(orb.x + k * INNER, orb.y + s * INNER, orb.x + k * (OUTER + 7.0), orb.y + s * (OUTER + 7.0), 0.5, WHITE.alpha(0.045));
    }
}

/// The innermost and outermost wave of an orb, and how far around it the mouse reaches.
const INNER: f32 = 31.0;
const OUTER: f32 = 74.0;
pub const RADIUS: f32 = 85.0;

fn ring(position: f32) -> f32 {
    INNER + (OUTER - INNER) * position
}

/// The position whose wave has this radius.
pub fn position(radius: f32) -> f32 {
    ((radius - INNER) / (OUTER - INNER)).clamp(0.0, 1.0)
}

/// An oscillator as rings of light: every wave of its table around the one before.
pub struct Orb {
    pub x: f32,
    pub y: f32,
    pub colors: Pair,
    pub name: &'static str,
}

/// A drawn orb: which table, whether it's on, at which scale.
pub struct Rings {
    key: (usize, bool, f32),
    picture: Pixmap,
}

/// Half the size of an orb's picture.
const REACH: f32 = 86.0;

/// The outline of a wave wrapped around a circle.
fn wrap(x: f32, y: f32, r: f32, depth: f32, turn: f32, wave: &[f32; POINTS]) -> Option<tiny_skia::Path> {
    let mut p = PathBuilder::new();
    for (i, v) in wave.iter().enumerate() {
        let (s, k) = (TAU * i as f32 / POINTS as f32 + turn - PI * 0.5).sin_cos();
        let r = r + depth * v;
        if i == 0 { p.move_to(x + k * r, y + s * r) } else { p.line_to(x + k * r, y + s * r) }
    }
    p.close();
    p.finish()
}

fn frame(position: f32) -> usize {
    (position * (FRAMES - 1) as f32).round() as usize
}

impl Orb {
    /// Draws all waves of the table, faintly.
    pub fn draw(&self, c: &mut Canvas, rings: &mut Option<Rings>, table: usize, on: bool) {
        let key = (table, on, c.scale);
        if rings.as_ref().is_none_or(|r| r.key != key) {
            let size = (REACH * 2.0 * c.scale).ceil() as u32;
            let Some(mut pm) = Pixmap::new(size, size) else { return };
            self.rings(&mut Canvas { pm: &mut pm, scale: c.scale, fonts: c.fonts }, table, on);
            *rings = Some(Rings { key, picture: pm });
        }
        let Some(rings) = rings else { return };
        let at = |v: f32| ((v - REACH) * c.scale).round() as i32;
        c.pm.draw_pixmap(at(self.x), at(self.y), rings.picture.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    }

    fn rings(&self, c: &mut Canvas, table: usize, on: bool) {
        let m = REACH;
        if let Some(p) = PathBuilder::from_circle(m, m, REACH).filter(|_| on) {
            let ink = self.colors.1;
            c.fill_with(&p, radial(m, m, REACH, &[(0.0, ink.alpha(0.0)), (0.45, ink.alpha(0.13)), (1.0, ink.alpha(0.0))], 1.0), None);
        }
        let waves = &tables()[table].picture;
        for (i, wave) in waves.iter().enumerate() {
            let t = i as f32 / (FRAMES - 1) as f32;
            let ink = if on { self.colors.1.mix(self.colors.0, t) } else { theme::TEXT_DIM };
            if let Some(p) = wrap(m, m, ring(t), 4.0, 0.0, wave) {
                c.stroke(&p, 0.8, ink.alpha(if on { 0.16 + 0.16 * t } else { 0.16 }));
            }
        }
    }

    /// Draws the wave that sounds. `set` is where the position was put, `now` where the sound is.
    #[allow(clippy::too_many_arguments)]
    pub fn play(&self, c: &mut Canvas, table: usize, set: f32, now: f32, on: bool, hot: bool, turn: f32) {
        let (x, y) = (self.x, self.y);
        let r = ring(now);
        let ink = if on { self.colors.1.mix(self.colors.0, 0.35 + 0.65 * now) } else { theme::TEXT_DIM };
        if let Some(p) = wrap(x, y, r, 9.0, turn, &tables()[table].picture[frame(now)]) {
            if on {
                for (width, light) in [(12.0, 0.06), (7.0, 0.10), (3.8, 0.22)] {
                    c.stroke(&p, width, ink.alpha(light));
                }
            }
            c.stroke(&p, 1.7, if on { ink.mix(WHITE, 0.45) } else { ink });
        }
        // The handle stays where the player put it.
        let hx = x + ring(set);
        c.line(x + INNER - 6.0, y, x + OUTER + 5.0, y, 0.8, WHITE.alpha(if hot { 0.3 } else { 0.12 }));
        c.circle(hx, y, if hot { 7.0 } else { 5.6 }, BLACK.alpha(0.6));
        c.circle(hx, y, if hot { 5.4 } else { 4.2 }, if on { SNOW } else { theme::TEXT_SUB });
        c.text(x, y - 5.0, 19.0, true, Align::Center, if on { SNOW } else { theme::TEXT_SUB }, self.name);
        c.text(x, y + 11.0, 9.5, false, Align::Center, theme::TEXT_SUB, &format!("{:.0}%", set * 100.0));
    }
}

/// Joins the two ends of a route.
pub fn cable(c: &mut Canvas, x: f32, top: f32, bottom: f32, on: bool) {
    let mut p = PathBuilder::new();
    p.move_to(x + 9.0, top);
    p.cubic_to(x - 5.0, top, x - 5.0, bottom, x + 6.0, bottom);
    if let Some(p) = p.finish() {
        c.stroke(&p, 1.6, LIME.0.alpha(if on { 0.9 } else { 0.18 }));
    }
}

/// A curve on a screen, from left to right, with fainter ones that lead up to it.
pub struct Graph {
    /// The screen it is on.
    pub at: [f32; 4],
    /// The value the fainter curves start from: 0 for levels, 0.5 for what swings both ways.
    pub rest: f32,
    pub colors: Pair,
}

const LAYERS: usize = 9;

impl Graph {
    pub const fn new(at: [f32; 4], rest: f32, colors: Pair) -> Self {
        Self { at, rest, colors }
    }

    fn point(&self, along: f32, value: f32) -> (f32, f32) {
        let [x, y, w, h] = self.at;
        (x + 3.0 + (w - 6.0) * along, y + h - 5.0 - (h - 11.0) * value)
    }

    pub fn screen(&self, c: &mut Canvas) {
        screen(c, self.at, (self.at[2] / 24.0) as usize, if self.at[3] > 45.0 { 4 } else { 2 });
    }

    /// `f` gives the value, 0 to 1, for each place, 0 to 1.
    pub fn draw(&self, c: &mut Canvas, on: bool, f: impl Fn(f32) -> f32) {
        let steps = (self.at[2] - 6.0) as usize * 2;
        let values: Vec<f32> = (0..=steps).map(|i| f(i as f32 / steps as f32).clamp(0.0, 1.0)).collect();
        let (hot, deep) = if on { self.colors } else { (theme::TEXT_DIM, theme::TEXT_DIM) };
        let path = |size: f32| {
            let mut p = PathBuilder::new();
            for (i, v) in values.iter().enumerate() {
                let (x, y) = self.point(i as f32 / steps as f32, self.rest + (v - self.rest) * size);
                if i == 0 { p.move_to(x, y) } else { p.line_to(x, y) }
            }
            p
        };
        let [_, y, _, h] = self.at;
        // Light between the curve and where it rests.
        let mut area = path(1.0);
        for at in [1.0, 0.0] {
            let (x, y) = self.point(at, self.rest);
            area.line_to(x, y);
        }
        area.close();
        if let Some(p) = area.finish().filter(|_| on) {
            let strong = hot.mix(deep, 0.4).alpha(0.26);
            let (middle, bottom) = if self.rest > 0.0 { (0.03, strong) } else { (0.14, deep.alpha(0.05)) };
            c.fill_with(&p, linear(0.0, y, 0.0, y + h, &[(0.0, strong), (0.5, deep.alpha(middle)), (1.0, bottom)]), None);
        }
        for i in 1..LAYERS {
            let t = i as f32 / LAYERS as f32;
            if let Some(p) = path(t).finish() {
                c.stroke(&p, 0.7, deep.mix(hot, t).alpha(if on { 0.16 + 0.26 * t } else { 0.2 }));
            }
        }
        if let Some(p) = path(1.0).finish() {
            if on {
                for (width, light) in [(9.0, 0.07), (5.0, 0.13), (3.0, 0.22)] {
                    c.stroke(&p, width, hot.alpha(light));
                }
            }
            c.stroke(&p, 1.5, if on { hot.mix(WHITE, 0.42) } else { hot });
        }
    }

    /// Marks where the sound is.
    pub fn dot(&self, c: &mut Canvas, along: f32, value: f32) {
        let (x, y) = self.point(along, value.clamp(0.0, 1.0));
        c.circle(x, y, 5.8, SNOW.alpha(0.2));
        c.circle(x, y, 3.2, SNOW);
    }

    /// A line at `value`.
    pub fn level(&self, c: &mut Canvas, value: f32) {
        let (a, b) = (self.point(0.0, value.clamp(0.0, 1.0)), self.point(1.0, 0.0));
        c.line(a.0, a.1, b.0, a.1, 1.0, SNOW.alpha(0.55));
    }
}

/// How loud the filter lets through what, from the lowest frequency (0) to the highest (1).
pub fn response(v: &Values) -> impl Fn(f32) -> f32 {
    let kind = v.choice(P::Filter);
    let (at, reso) = (v.get(P::Cutoff as usize), v.plain(P::Resonance));
    move |t: f32| -> f32 {
        // Octaves above the cutoff.
        let o = (t - at) * 9.97;
        let peak = |o: f32| 0.42 * reso * (-(o * 2.6).powi(2)).exp();
        let slope = |o: f32, steep: f32| 0.6 - 0.12 * steep * (1.0 + (o * 3.0).exp()).ln() / 3.0;
        let bump = |o: f32, narrow: f32| (-(o * narrow).powi(2)).exp();
        match kind {
            0 => 0.6,
            1 => slope(o, 2.2) + peak(o),
            2 => slope(o, 4.2) + peak(o),
            3 => slope(-o, 3.0) + peak(o),
            4 => slope(o.abs(), 1.4) + 0.05 + peak(o) - 0.12,
            5 => 0.6 - 0.55 * bump(o, 3.4 - 2.0 * reso),
            6 => 0.35 + (0.1 + 0.4 * reso) * (PI * 2f32.powf(o.min(3.0))).cos() * (1.0 - (o - 1.6).max(0.0)).clamp(0.0, 1.0),
            7 => (0..3).map(|i| [0.95, 0.75, 0.55][i] * bump(o - [-0.7, 0.9, 2.3][i], 1.0 + 1.4 * reso)).fold(0.1, f32::max),
            _ => 0.65 - (0..3).map(|i| (0.3 + 0.25 * reso) * bump(o - 1.4 * (i as f32 - 1.0), 2.6)).sum::<f32>(),
        }
    }
}

/// The screen of the wobble lane.
pub fn lane(c: &mut Canvas, [x, y, w, h]: [f32; 4]) {
    screen(c, [x, y, w, h], 8, 4);
}

/// One step of the lane, with as many waves as it has wobbles.
pub fn step(area: [f32; 4], v: &Values, i: usize) -> (Graph, impl Fn(f32) -> f32 + use<>) {
    let shape = v.choice(P::WobbleShape);
    let count = COUNTS[v.choice(P::Count1 as usize + i)].1;
    let peak = v.plain(P::Peak1 as usize + i);
    // Slow to fast goes from cold to hot.
    let heat = (count / 8.0).min(1.0).sqrt();
    let hot = if heat < 0.5 { LIME.1.mix(LIME.0, heat * 2.0) } else { LIME.0.mix(EMBER.0, (heat - 0.5) * 2.0) };
    let graph = Graph::new(area, 0.0, (hot, hot.mix(REEF.0, 0.45)));
    (graph, move |t| peak * if count == 0.0 { 1.0 } else { crate::dsp::motion::wobble(shape, (t * count).fract()) })
}

/// An envelope from the start of a note to its end.
pub fn envelope(v: &Values, first: usize) -> impl Fn(f32) -> f32 {
    // Times on the knobs' own scale, or a long release would hide the rest.
    let (a, d, s, r) = (0.03 + 0.24 * v.get(first), 0.05 + 0.24 * v.get(first + 1), v.plain(first + 2), 0.04 + 0.26 * v.get(first + 3));
    let hold = 0.97 - a - d - r;
    move |t| {
        let fall = |x: f32| (1.0 - x.clamp(0.0, 1.0)).powi(2);
        if t < a { (t / a).powf(0.7) } else if t < a + d + hold { s + (1.0 - s) * fall((t - a) / d) } else { s * fall((t - a - d - hold) / r) }
    }
}

pub fn lfo(shape: usize) -> impl Fn(f32) -> f32 {
    move |t| 0.5 + 0.5 * crate::dsp::motion::lfo(shape, t * 0.9999, 3)
}

/// Three waves through the distortion.
pub fn distortion(v: &Values) -> impl Fn(f32) -> f32 {
    let (mode, drive, mix) = (v.choice(P::DistMode), v.plain(P::DistDrive), v.plain(P::DistMix));
    let gain = 1.0 + 5.0 * drive;
    move |t| {
        let x = (TAU * 3.0 * t).sin();
        let y = if mode == 3 { let steps = 6.0 - 4.0 * drive; (x * steps).round() / steps } else { crate::dsp::effects::shape(mode, x * gain) };
        0.5 + 0.42 * (x + mix * (y - x))
    }
}

/// From the left ear to the right: wide sounds reach further, the chorus ripples, the squash fills up.
pub fn body(v: &Values) -> impl Fn(f32) -> f32 {
    let (squash, chorus, width) = (v.plain(P::Squash), v.plain(P::Chorus), v.get(P::Width as usize));
    move |t| {
        let far = (2.0 * t - 1.0).abs() / (0.12 + 0.85 * width);
        let shape = 0.9 * (-(far * 1.25).powi(2 + (squash * 4.0) as i32)).exp();
        shape * (1.0 - 0.32 * chorus * (0.5 + 0.5 * (TAU * 11.0 * t).cos()))
    }
}

/// Two bars with an echo wherever one falls.
pub fn echoes(v: &Values) -> impl Fn(f32) -> f32 {
    let (mix, repeats) = (v.plain(P::DelayMix), v.plain(P::DelayFeedback));
    let every = crate::params::RATES[v.choice(P::DelayTime)].1 / 8.0;
    move |t| {
        // Each one starts at once and dies away.
        let pulse = |at: f32| if t < at { 0.0 } else { (-(t - at) * 34.0).exp() * ((t - at) * 150.0).min(1.0) };
        let mut y = 1.1 * pulse(0.02);
        let mut level = 0.35 + 0.6 * mix;
        for n in 1..32 {
            let at = 0.02 + n as f32 * every;
            if at > 0.96 {
                break;
            }
            y += level * pulse(at);
            level *= repeats;
        }
        0.06 + 0.94 * y
    }
}

/// The tail of the reverb.
pub fn tail(v: &Values) -> impl Fn(f32) -> f32 {
    let (mix, size) = (v.plain(P::ReverbMix), v.plain(P::ReverbSize));
    move |t| {
        let grain = 0.5 + 0.25 * (TAU * 17.0 * t).sin() * (TAU * 5.0 * t).cos() + 0.25 * (TAU * 31.0 * t + 1.0).sin();
        let fall = (-t * (7.0 - 5.5 * size)).exp() * (t * 60.0).min(1.0) * ((1.0 - t) * 14.0).min(1.0);
        0.08 + (0.35 + 0.6 * mix) * fall * (0.62 + 0.45 * grain)
    }
}

/// Two bars of sixteenths of the arpeggiator for three held notes.
pub fn arp(v: &Values) -> impl Fn(f32) -> f32 {
    let (mode, octaves, gate, swing) = (v.choice(P::ArpMode), v.plain(P::ArpOctaves) as usize, v.plain(P::ArpGate), v.plain(P::ArpSwing));
    move |t| {
        let pair = t * 15.999;
        let late = 0.5 + 0.25 * swing;
        let f = pair.fract();
        let (n, begins, room) = if f < late { (pair as usize * 2, 0.0, late) } else { (pair as usize * 2 + 1, late, 1.0 - late) };
        let total = 3 * octaves.max(1);
        let i = match mode {
            0 => return 0.1,
            1 => n % total,
            2 => total - 1 - n % total,
            3 => { let i = n % (total * 2 - 2); if i < total { i } else { total * 2 - 2 - i } }
            4 => (n * 7 + n * n * 3) % total,
            _ => total - 1,
        };
        if (f - begins) / room < 0.1 + 0.85 * gate { 0.3 + 0.7 * (i + 1) as f32 / total as f32 } else { 0.06 }
    }
}

pub fn key(c: &mut Canvas, [x, y, w, h]: [f32; 4], black: bool, lit: Option<Pair>) {
    if black {
        c.round(x - 1.2, y - 4.0, w + 4.4, h + 8.0, 4.0, BLACK.alpha(0.22));
        c.round(x - 0.8, y - 4.0, w + 2.4, h + 6.0, 3.5, BLACK.alpha(0.4));
        let (side, a, b) = lit.map_or((Ink::hex(0x0b0b0b), Ink::hex(0x1d1d1d), Ink::hex(0x2d2d2d)), |(l, m)| (m.mix(BLACK, 0.5), m, l));
        c.round(x, y - 4.0, w, h + 4.0, 3.0, side);
        let Some(p) = rounded(x + 1.4, y - 4.0, w - 2.8, h - 0.5, 2.4) else { return };
        c.fill_with(&p, linear(x, y, x, y + h, &[(0.0, a), (1.0, b)]), None);
        c.rect(x + 3.0, y + h - 5.4, w - 6.0, 0.7, WHITE.alpha(0.22));
    } else {
        let Some(p) = rounded(x + 0.6, y - 4.0, w - 1.2, h + 1.5, 3.5) else { return };
        let (top, low) = lit.map_or((Ink::hex(0xdadada), Ink::hex(0xf0f0f0)), |(l, m)| (m, l));
        c.fill_with(&p, linear(x, y, x, y + h, &[(0.0, top.mix(BLACK, 0.55)), (0.08, top.mix(BLACK, 0.12)), (0.2, top), (0.93, low), (0.955, low.mix(BLACK, 0.12)), (1.0, low.mix(BLACK, 0.3))]), None);
    }
}
