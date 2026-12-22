//! What makes the window look the way it does: glowing waves, screens and keys. The front is plain and
//! dark; light only comes from what sounds.

use std::f32::consts::{PI, TAU};

use ghostnote_kit::params::Values;
use ghostnote_kit::ui::paint::*;
use ghostnote_kit::ui::{HEIGHT, TOP, WIDTH};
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

/// The front that everything is set into.
pub fn front(c: &mut Canvas) {
    if let Some(p) = rounded(0.0, 0.0, WIDTH, TOP - 1.0, 0.0) {
        c.fill_with(&p, linear(0.0, 0.0, 0.0, TOP, &[(0.0, Ink::hex(0x2a2a2a)), (1.0, Ink::hex(0x1b1b1b))]), None);
    }
    c.rect(0.0, 0.0, WIDTH, 0.8, WHITE.alpha(0.14));
    c.rect(0.0, TOP - 1.0, WIDTH, HEIGHT - TOP + 1.0, BLACK);
}

/// A section of the front. Sections meet in a narrow seam and reach the edges of the window. `lit`
/// marks its title.
pub fn section(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, lit: Option<Ink>) {
    let (left, right) = (if x < 13.0 { 0.0 } else { x - 3.4 }, if x + w > WIDTH - 13.0 { WIDTH } else { x + w + 3.4 });
    let (y, h, w) = (y - 3.4, h + 6.8, right - left);
    let Some(p) = rounded(left, y, w, h, 1.5) else { return };
    c.fill_with(&p, linear(left, y, left, y + h, &[(0.0, Ink::hex(0x2b2b2b)), (0.25, Ink::hex(0x242424)), (1.0, Ink::hex(0x1c1c1c))]), None);
    c.rect(left + 1.0, y, w - 2.0, 0.8, WHITE.alpha(0.13));
    c.rect(left, y + h - 0.8, w, 0.8, BLACK.alpha(0.5));
    if let Some(ink) = lit {
        c.rect(x + 8.0, y + 12.4, 2.4, 10.0, ink);
    }
}

/// The tabs grow out of the section below them.
pub fn tab(c: &mut Canvas, [x, y, w, h]: [f32; 4], open: bool, ink: Ink) {
    let (top, low) = if open { (0x313131, 0x2b2b2b) } else { (0x1a1a1a, 0x121212) };
    if let Some(p) = rounded(x, y, w, h + 3.0, 2.0) {
        c.fill_with(&p, linear(x, y, x, y + h, &[(0.0, Ink::hex(top)), (1.0, Ink::hex(low))]), None);
    }
    if open {
        c.rect(x, y, w, 1.8, ink);
    } else {
        c.rect(x + 1.0, y, w - 2.0, 0.7, WHITE.alpha(0.07));
        c.rect(x, y + h - 0.6, w, 1.4, BLACK);
    }
}

/// A screen set into the front, with a grid of `columns` by `rows`.
fn screen(c: &mut Canvas, [x, y, w, h]: [f32; 4], columns: usize, rows: usize) {
    c.round(x - 0.5, y, w + 1.0, h + 1.2, 3.0, WHITE.alpha(0.12));
    c.round(x - 1.0, y - 1.0, w + 2.0, h + 1.6, 3.0, BLACK);
    let Some(p) = rounded(x, y, w, h, 2.0) else { return };
    c.fill_with(&p, linear(x, y, x, y + h, &[(0.0, Ink::hex(0x050505)), (0.2, Ink::hex(0x0b0b0b)), (1.0, Ink::hex(0x101010))]), None);
    for i in 1..columns {
        c.rect(x + w * i as f32 / columns as f32, y + 1.0, 0.6, h - 2.0, WHITE.alpha(0.055));
    }
    for i in 1..rows {
        c.rect(x + 1.0, y + h * i as f32 / rows as f32, w - 2.0, 0.6, WHITE.alpha(0.055));
    }
}

/// The screen behind an orb.
pub fn scope(c: &mut Canvas, orb: &Orb) {
    let b = [orb.x - 88.0, orb.y - 92.0, 176.0, 184.0];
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

/// A small orb for everything that isn't a wavetable: a value for every direction, clockwise from
/// the top, drawn as rings that grow to its full size.
pub struct Dial {
    /// The screen it is on.
    pub at: [f32; 4],
    pub inner: f32,
    pub outer: f32,
    pub colors: Pair,
}

const DIAL_POINTS: usize = 180;
const DIAL_RINGS: usize = 9;

impl Dial {
    /// One with a name in the middle.
    pub const fn named(at: [f32; 4], colors: Pair) -> Self {
        Self { at, inner: 20.0, outer: 45.0, colors }
    }

    fn center(&self) -> (f32, f32) {
        (self.at[0] + self.at[2] * 0.5, self.at[1] + self.at[3] * 0.5)
    }

    fn point(&self, turn: f32, value: f32) -> (f32, f32) {
        let (x, y) = self.center();
        let (s, k) = (TAU * turn - PI * 0.5).sin_cos();
        let r = self.inner + (self.outer - self.inner) * value;
        (x + k * r, y + s * r)
    }

    pub fn screen(&self, c: &mut Canvas) {
        screen(c, self.at, 0, 0);
    }

    fn path(&self, values: &[f32; DIAL_POINTS], size: f32) -> Option<tiny_skia::Path> {
        let mut p = PathBuilder::new();
        for (i, v) in values.iter().enumerate() {
            let (x, y) = self.point(i as f32 / DIAL_POINTS as f32, v * size);
            if i == 0 { p.move_to(x, y) } else { p.line_to(x, y) }
        }
        p.close();
        p.finish()
    }

    /// `f` gives the value, 0 to 1, for each direction, 0 to 1.
    pub fn draw(&self, c: &mut Canvas, on: bool, name: &str, f: impl Fn(f32) -> f32) {
        let (x, y) = self.center();
        let values: [f32; DIAL_POINTS] = std::array::from_fn(|i| f(i as f32 / DIAL_POINTS as f32).clamp(0.0, 1.0));
        let (hot, deep) = if on { self.colors } else { (theme::TEXT_DIM, theme::TEXT_DIM) };
        let reach = self.outer + 8.0;
        if let Some(p) = PathBuilder::from_circle(x, y, reach).filter(|_| on) {
            c.fill_with(&p, radial(x, y, reach, &[(0.0, deep.alpha(0.05)), (0.5, deep.alpha(0.16)), (1.0, deep.alpha(0.0))], 1.0), None);
        }
        for i in 0..DIAL_RINGS {
            let t = i as f32 / DIAL_RINGS as f32;
            if let Some(p) = self.path(&values, t) {
                c.stroke(&p, 0.7, deep.mix(hot, t).alpha(if on { 0.2 + 0.25 * t } else { 0.2 }));
            }
        }
        if let Some(p) = self.path(&values, 1.0) {
            if on {
                for (width, light) in [(8.0, 0.07), (4.6, 0.13), (2.8, 0.22)] {
                    c.stroke(&p, width, hot.alpha(light));
                }
            }
            c.stroke(&p, 1.4, if on { hot.mix(WHITE, 0.4) } else { hot });
        }
        c.text(x, y + 0.5, 11.0, true, Align::Center, if on { SNOW } else { theme::TEXT_SUB }, name);
    }

    /// Marks where the sound is.
    pub fn dot(&self, c: &mut Canvas, turn: f32, value: f32) {
        let (x, y) = self.point(turn, value.clamp(0.0, 1.0));
        c.circle(x, y, 5.6, SNOW.alpha(0.2));
        c.circle(x, y, 3.2, SNOW);
    }

    /// A ring at `value`.
    pub fn level(&self, c: &mut Canvas, value: f32) {
        let (x, y) = self.center();
        c.ring(x, y, self.inner + (self.outer - self.inner) * value.clamp(0.0, 1.0), 1.2, SNOW.alpha(0.6));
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

/// Low frequencies are on top, high ones at the bottom, on both sides.
pub fn mirrored(turn: f32) -> f32 {
    1.0 - (2.0 * turn - 1.0).abs()
}

/// The screen of the wobble lane.
pub fn lane(c: &mut Canvas, [x, y, w, h]: [f32; 4]) {
    screen(c, [x, y, w, h], 8, 0);
}

/// One step of the lane: as many petals as it has wobbles.
pub fn step(area: [f32; 4], v: &Values, i: usize) -> (Dial, impl Fn(f32) -> f32 + use<>) {
    let shape = v.choice(P::WobbleShape);
    let count = COUNTS[v.choice(P::Count1 as usize + i)].1;
    let peak = v.plain(P::Peak1 as usize + i);
    // Slow to fast goes from cold to hot.
    let heat = (count / 8.0).min(1.0).sqrt();
    let hot = if heat < 0.5 { LIME.1.mix(LIME.0, heat * 2.0) } else { LIME.0.mix(EMBER.0, (heat - 0.5) * 2.0) };
    let dial = Dial { at: area, inner: 7.0, outer: 28.0, colors: (hot, hot.mix(REEF.0, 0.45)) };
    (dial, move |t| peak * if count == 0.0 { 1.0 } else { crate::dsp::motion::wobble(shape, (t * count).fract()) })
}

/// An envelope once around the clock, starting at the top.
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

/// Wide sounds reach left and right, the chorus ripples, the squash fills up.
pub fn body(v: &Values) -> impl Fn(f32) -> f32 {
    let (squash, chorus, width) = (v.plain(P::Squash), v.plain(P::Chorus), v.get(P::Width as usize));
    move |t| {
        let side = (TAU * t).sin().abs();
        let shape = (1.0 - side) * 0.62 + side * (0.1 + 0.9 * width);
        shape + (0.72 - shape) * squash * 0.7 + 0.12 * chorus * (TAU * 9.0 * t).sin()
    }
}

/// Two bars around the clock with an echo wherever one falls.
pub fn echoes(v: &Values) -> impl Fn(f32) -> f32 {
    let (mix, repeats) = (v.plain(P::DelayMix), v.plain(P::DelayFeedback));
    let every = crate::params::RATES[v.choice(P::DelayTime)].1 / 8.0;
    move |t| {
        // The note itself is at the top.
        let pulse = |at: f32| (-((t - at) * 60.0).powi(2)).exp();
        let mut y = pulse(0.0) + pulse(1.0);
        let mut level = 0.35 + 0.6 * mix;
        for n in 1..32 {
            let at = n as f32 * every;
            if at > 0.96 {
                break;
            }
            y += level * pulse(at);
            level *= repeats;
        }
        0.06 + 0.94 * y
    }
}

/// The tail of the reverb, dying away around the clock.
pub fn tail(v: &Values) -> impl Fn(f32) -> f32 {
    let (mix, size) = (v.plain(P::ReverbMix), v.plain(P::ReverbSize));
    move |t| {
        let grain = 0.5 + 0.25 * (TAU * 23.0 * t).sin() * (TAU * 7.0 * t).cos() + 0.25 * (TAU * 41.0 * t + 1.0).sin();
        let fall = (-t * (7.0 - 5.5 * size)).exp() * (t * 60.0).min(1.0) * ((1.0 - t) * 14.0).min(1.0);
        0.08 + (0.35 + 0.6 * mix) * fall * (0.62 + 0.45 * grain)
    }
}

/// Sixteen steps of the arpeggiator for three held notes.
pub fn arp(v: &Values) -> impl Fn(f32) -> f32 {
    let (mode, octaves, gate, swing) = (v.choice(P::ArpMode), v.plain(P::ArpOctaves) as usize, v.plain(P::ArpGate), v.plain(P::ArpSwing));
    move |t| {
        let pair = t * 8.0;
        let late = 0.5 + 0.25 * swing;
        let f = pair.fract();
        let (n, begins, room) = if f < late { (pair as usize * 2, 0.0, late) } else { (pair as usize * 2 + 1, late, 1.0 - late) };
        let total = 3 * octaves.max(1);
        let i = match mode {
            0 => return 0.12,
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
        // Its shadow falls on the keys below, longer the higher it stands.
        c.round(x - 0.6, y - 2.0, w + 4.0, h + if lit.is_some() { 3.0 } else { 6.0 }, 2.0, BLACK.alpha(0.5));
        c.round(x - 1.0, y - 2.0, w + 2.0, h + 3.0, 2.0, BLACK);
        let front = if lit.is_some() { 2.5 } else { 6.0 };
        let (side, a, b) = lit.map_or((Ink::hex(0x141414), Ink::hex(0x1f1f1f), Ink::hex(0x373737)), |(l, m)| (m.mix(BLACK, 0.55), m, l));
        c.round(x, y - 2.0, w, h + 2.0, 1.6, side);
        if let Some(p) = rounded(x + 1.8, y - 2.0, w - 3.6, h + 1.0 - front, 1.6) {
            c.fill_with(&p, linear(x, y, x, y + h - front, &[(0.0, a), (0.85, b), (1.0, b.mix(WHITE, 0.12))]), None);
        }
    } else {
        let Some(p) = rounded(x + 0.5, y - 2.0, w - 1.0, h + 1.0, 1.8) else { return };
        let (top, low) = lit.map_or((Ink::hex(0x8f8f8f), Ink::hex(0xd6d6d6)), |(l, m)| (m, l));
        c.fill_with(&p, linear(x, y, x, y + h, &[(0.0, top.mix(BLACK, 0.45)), (0.16, top), (0.9, low), (0.93, low.mix(BLACK, 0.18)), (1.0, low.mix(BLACK, 0.42))]), None);
        c.rect(x + 0.9, y, 0.7, h - 6.0, WHITE.alpha(0.16));
    }
}
