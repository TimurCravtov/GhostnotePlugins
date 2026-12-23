//! A picture of the instrument that is chosen, with the notes it plays, and what a click on it does.
//! Sections show their front desk, ensembles everybody who is in them.

pub mod brass;
pub mod keys;
pub mod pen;
pub mod percussion;
pub mod strings;
pub mod winds;

use std::f32::consts::{PI, TAU};

use ghostnote_kit::ui::inside;
use ghostnote_kit::ui::paint::*;
use tiny_skia::PathBuilder;

use super::stage::who;
use crate::dsp::model::{Family, MODELS, Sound, index_of};
use pen::*;
use strings::BOWED;

/// The picture, from one side of the window to the other.
pub const BOX: [f32; 4] = [0.0, 108.0, 1040.0, 184.0];
/// Where the middle of an instrument is; the stage is to the left of it.
const MIDDLE: (f32, f32) = (638.0, BOX[1] + BOX[3] * 0.5);
const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

pub fn is_black(note: u8) -> bool {
    matches!(note % 12, 1 | 3 | 6 | 8 | 10)
}

/// Someone in the picture.
struct Player {
    /// The instrument that is drawn.
    solo: usize,
    /// The one that sounds: a section, where the picture shows one of its players.
    model: usize,
    x: f32,
    y: f32,
    size: f32,
    turn: f32,
    /// In the back, where nothing moves.
    behind: bool,
}

/// One player of a section.
fn soloist(m: usize) -> usize {
    match MODELS[m].name {
        "Violins" => index_of("Solo Violin"),
        "Violas" => index_of("Solo Viola"),
        "Cellos" => index_of("Solo Cello"),
        "Double Basses" => index_of("Solo Bass"),
        "Trumpets" => index_of("Trumpet"),
        "Horns" => index_of("French Horn"),
        "Trombones" => index_of("Trombone"),
        _ => m,
    }
}

/// Everybody in the picture, those in the back first.
fn players(m: usize) -> Vec<Player> {
    let solo = soloist(m);
    if let Sound::Zones(_) = MODELS[m].sound {
        let all = who(m);
        let columns = if all.len() > 4 { all.len().div_ceil(if all.len() > 8 { 3 } else { 2 }) } else { 2 };
        let rows = all.len().div_ceil(columns);
        let (w, h) = (790.0 / columns as f32, 180.0 / rows as f32);
        let count = all.len();
        let size = (w / 790.0).min(h / 190.0);
        return all
            .into_iter()
            .enumerate()
            .map(|(i, model)| {
                let (column, row) = (i % columns, i / columns);
                // The last row may be shorter, and is in the middle then.
                let missing = if row + 1 == rows { columns * rows - count } else { 0 };
                let (x, y) = (w * (column as f32 + 0.5 + missing as f32 * 0.5) - 395.0, h * (row as f32 + 0.5) - 90.0);
                Player { solo: soloist(model), model, x, y, size, turn: 0.0, behind: false }
            })
            .collect();
    }
    let one = |x, y, size, turn, behind| Player { solo, model: m, x, y, size, turn, behind };
    if solo == m {
        return vec![one(0.0, 0.0, 1.0, 0.0, false)];
    }
    vec![one(150.0, -52.0, 0.64, -5.0, true), one(-150.0, -40.0, 0.64, 4.0, true), one(20.0, 22.0, 0.76, 0.0, false)]
}

fn bowed(solo: usize) -> Option<&'static strings::Bowed> {
    match MODELS[solo].name {
        "Solo Violin" => Some(&BOWED[0]),
        "Solo Viola" => Some(&BOWED[1]),
        "Solo Cello" => Some(&BOWED[2]),
        "Solo Bass" => Some(&BOWED[3]),
        _ => None,
    }
}

/// The part of an instrument that never moves.
fn draw(p: &mut Pen, solo: usize) {
    if let Some(b) = bowed(solo) {
        return b.draw(p);
    }
    let range = MODELS[solo].range;
    let rosewood = Tone::hex(0x240a06, 0x7d2f1c, 0xd98662);
    match MODELS[solo].name {
        "Piccolo" => winds::flute(p, 400.0, 11.0, BLACKWOOD, SILVER),
        "Flute" => winds::flute(p, 730.0, 14.0, SILVER, SILVER),
        "Alto Flute" => winds::flute(p, 740.0, 18.0, SILVER, GOLD),
        "Oboe" => winds::oboe(p, false),
        "English Horn" => winds::oboe(p, true),
        "Clarinet" => winds::clarinet(p),
        "Bass Clarinet" => winds::bass_clarinet(p),
        "Bassoon" => winds::bassoon(p),
        "Contrabassoon" => winds::contrabassoon(p),
        "Trumpet" => brass::trumpet(p, false),
        "Cornet" => brass::trumpet(p, true),
        "French Horn" => brass::horn(p),
        "Trombone" => brass::trombone(p, false),
        "Bass Trombone" => brass::trombone(p, true),
        "Tuba" => brass::tuba(p),
        "Timpani" => percussion::timpani(p),
        "Bass Drum" => percussion::bass_drum(p),
        "Snare Drum" => percussion::snare(p),
        "Crash Cymbals" => percussion::crash(p),
        "Suspended Cymbal" => percussion::suspended(p),
        "Tam-tam" => percussion::tam_tam(p),
        "Triangle" => percussion::triangle(p),
        "Tambourine" => percussion::tambourine(p),
        "Xylophone" => percussion::keyboard(p, range, Tone::hex(0x5a2110, 0xb0532c, 0xf0a878), Some(SILVER)),
        "Marimba" => percussion::keyboard(p, range, rosewood, Some(GOLD)),
        "Vibraphone" => percussion::keyboard(p, range, SILVER, Some(SILVER)),
        "Glockenspiel" => percussion::keyboard(p, range, Tone::hex(0x5c646b, 0xc3cad0, 0xffffff), None),
        "Tubular Bells" => percussion::tubular_bells(p, range),
        "Harp" => keys::harp(p),
        "Piano" => keys::grand(p, range, false),
        "Celesta" => keys::celesta(p, range),
        "Harpsichord" => keys::grand(p, range, true),
        "Organ" => keys::organ(p, range),
        "Choir Women" => keys::choir(p, true),
        "Choir Men" => keys::choir(p, false),
        _ => {}
    }
}

/// What moves although nothing sounds: bows, valves and slides.
fn parts(p: &mut Pen, solo: usize, note: Option<u8>, bow: Option<(f32, f32)>) {
    if let (Some(b), Some((by, reach))) = (bowed(solo), bow) {
        b.bow(p, by, reach);
    }
    let lit = |on: bool| (on && note.is_some()).then_some(theme::ACCENT);
    let mut press = |places: &[f32; 3], top: f32, lowest: u8| {
        let down = note.map_or(0, |n| brass::valves(n, lowest));
        for (i, x) in places.iter().enumerate() {
            let on = down >> i & 1 == 1;
            brass::button(p, *x, top, on as u8 as f32, lit(on));
        }
    };
    match MODELS[solo].name {
        "Trumpet" | "Cornet" => press(&brass::TRUMPET_VALVES, -50.0, 58),
        "Tuba" => press(&brass::TUBA_VALVES, -34.0, 34),
        "Trombone" | "Bass Trombone" => brass::slide(p, note.map_or(0, |n| brass::position(n, 46)) as f32 / 6.0),
        _ => {}
    }
}

/// Something that shows a note.
enum Spot {
    /// A bar, pipe or key.
    Bar([f32; 4]),
    String(f32, f32, f32, f32),
    /// A skin or a plate: middle and size.
    Ring(f32, f32, f32, f32),
    /// Around a head: middle and size.
    Halo(f32, f32, f32, f32),
    /// Air that leaves to the right, from an opening so high.
    Wave(f32, f32, f32),
}

fn spots(solo: usize, note: u8) -> Vec<Spot> {
    use Spot::*;
    let range = MODELS[solo].range;
    let within = note.clamp(range.0, range.1);
    let bar = |all: Vec<(u8, [f32; 4])>| all.into_iter().filter(|b| b.0 == within).map(|b| Bar(b.1)).collect();
    match MODELS[solo].name {
        "Piccolo" => vec![Wave(206.0, 0.0, 11.0)],
        "Flute" => vec![Wave(371.0, 0.0, 14.0)],
        "Alto Flute" => vec![Wave(376.0, 0.0, 16.0)],
        "Oboe" => vec![Wave(322.0, 0.0, 26.0)],
        "English Horn" => vec![Wave(350.0, 0.0, 17.0)],
        "Clarinet" => vec![Wave(324.0, 0.0, 36.0)],
        "Bass Clarinet" => vec![Ring(356.0, -78.0, 38.0, 9.0)],
        "Bassoon" => vec![Ring(-342.0, -21.0, 7.0, 18.0)],
        "Contrabassoon" => vec![Ring(-334.0, -40.0, 8.0, 25.0)],
        "Trumpet" => vec![Wave(336.0, -27.0, 52.0)],
        "Cornet" => vec![Wave(258.0, -27.0, 52.0)],
        "French Horn" => vec![Ring(170.0, 0.0, 62.0, 60.0)],
        "Trombone" | "Bass Trombone" => vec![Wave(68.0, -26.0, 50.0)],
        "Tuba" => vec![Wave(314.0, 0.0, 78.0)],
        "Timpani" => percussion::TIMPANI
            .iter()
            .filter(|t| (t.2..=t.3).contains(&note))
            .map(|(x, r, ..)| Ring(*x, percussion::TIMPANI_Y, r - 4.0, r * 0.22))
            .collect(),
        "Bass Drum" => vec![Ring(0.0, 0.0, 72.0, 72.0)],
        "Snare Drum" => vec![Ring(0.0, -30.0, 140.0, 32.0)],
        "Crash Cymbals" => vec![Ring(-118.0, 0.0, 74.0, 78.0), Ring(118.0, 0.0, 74.0, 78.0)],
        "Suspended Cymbal" => vec![Ring(0.0, -14.0, 206.0, 41.0)],
        "Tam-tam" => vec![Ring(0.0, 6.0, 78.0, 78.0)],
        "Triangle" => vec![Ring(0.0, 14.0, 34.0, 34.0)],
        "Tambourine" => vec![Ring(0.0, -12.0, 154.0, 58.0)],
        "Xylophone" | "Marimba" | "Vibraphone" | "Glockenspiel" => bar(percussion::bars(range)),
        "Tubular Bells" => bar(percussion::tubes(range)),
        "Harp" => {
            let (x, y0, y1) = keys::harp_string(within);
            vec![String(x, y0, x, y1)]
        }
        "Piano" | "Harpsichord" => {
            let (x0, y0, x1, y1) = keys::grand_string(within, range);
            vec![Bar(keys::grand_key(within, range)), String(x0, y0, x1, y1)]
        }
        "Celesta" => vec![Bar(keys::celesta_key(within, range))],
        "Organ" => vec![Bar(keys::pipe(within, range))],
        "Choir Women" | "Choir Men" => keys::singers().iter().map(|(x, y, k)| Halo(*x, *y, 21.0 * k, 25.0 * k)).collect(),
        _ => vec![],
    }
}

fn show(p: &mut Pen, spot: &Spot, phase: f32) {
    match *spot {
        Spot::Bar([x, y, w, h]) => {
            p.stroke(rounded(x, y, w, h, 2.4), 6.0, theme::ACCENT.alpha(0.28));
            p.round(x, y, w, h, 2.4, theme::ACCENT.alpha(0.82));
        }
        Spot::String(x0, y0, x1, y1) => {
            let (dx, dy) = (x1 - x0, y1 - y0);
            let long = dx.hypot(dy).max(1.0);
            let bow = 4.0 * (phase * 3.3).sin();
            let bent = |by: f32| {
                let mut path = PathBuilder::new();
                path.move_to(x0, y0);
                path.quad_to(x0 + dx * 0.5 - dy / long * by, y0 + dy * 0.5 + dx / long * by, x1, y1);
                path.finish()
            };
            p.stroke(bent(0.0), 6.0, theme::ACCENT.alpha(0.3));
            p.stroke(bent(bow), 1.8, theme::ACCENT_HI);
        }
        Spot::Ring(x, y, rx, ry) => {
            p.fill(ellipse(x, y, rx, ry), theme::ACCENT.alpha(0.16));
            for i in 0..3 {
                let t = (phase * 0.022 + i as f32 / 3.0).fract();
                p.stroke(ellipse(x, y, rx * (0.25 + 0.75 * t), ry * (0.25 + 0.75 * t)), 2.4, theme::ACCENT_HI.alpha(0.8 * (1.0 - t)));
            }
        }
        Spot::Halo(x, y, rx, ry) => {
            for i in 0..2 {
                let t = (phase * 0.022 + i as f32 / 2.0).fract();
                p.stroke(ellipse(x, y, rx + 13.0 * t, ry + 13.0 * t), 2.2, theme::ACCENT_HI.alpha(0.8 * (1.0 - t)));
            }
        }
        Spot::Wave(x, y, r) => {
            for i in 0..3 {
                let t = (phase * 0.022 + i as f32 / 3.0).fract();
                let (rx, ry) = (6.0 + 34.0 * t, r * (0.55 + 0.45 * t));
                let mut arc = PathBuilder::new();
                for k in 0..=12 {
                    let a = PI * (k as f32 / 12.0 - 0.5) * 0.8;
                    let to = (x + rx * a.cos(), y + ry * a.sin());
                    if k == 0 { arc.move_to(to.0, to.1) } else { arc.line_to(to.0, to.1) }
                }
                p.stroke(arc.finish(), 2.6, theme::ACCENT_HI.alpha(0.85 * (1.0 - t)));
            }
        }
    }
}

/// The strings of a bowed instrument: at rest, vibrating, and stopped by a finger.
fn strings(p: &mut Pen, b: &strings::Bowed, notes: &[u8], phase: f32, names: bool) {
    let fingers = b.fingers(notes);
    b.strings(p);
    for (s, up, _) in &fingers {
        let from = if *up == 0 { b.nut } else { b.x(*up as f32) };
        let (width, ink) = b.look(*s);
        let swing = 3.2;
        let shape = |by: f32| {
            (0..=20).map(move |k| k as f32 / 20.0).map(move |t| {
                let x = from + (b.bridge - from) * t;
                (x, b.y(*s, x) + by * (PI * t).sin())
            })
        };
        let mut blur = PathBuilder::new();
        for (k, (x, y)) in shape(-swing).chain(shape(swing).collect::<Vec<_>>().into_iter().rev()).enumerate() {
            if k == 0 { blur.move_to(x, y) } else { blur.line_to(x, y) }
        }
        blur.close();
        p.fill(blur.finish(), theme::ACCENT.alpha(0.3));
        let mut now = PathBuilder::new();
        for (k, (x, y)) in shape(swing * (phase * (3.1 + 0.7 * *s as f32)).sin()).enumerate() {
            if k == 0 { now.move_to(x, y) } else { now.line_to(x, y) }
        }
        p.stroke(now.finish(), width, ink.mix(theme::ACCENT_HI, 0.8));
    }
    for (s, up, note) in fingers {
        let x = if up == 0 { b.nut - 12.0 } else { b.x(up as f32) };
        let y = b.y(s, x);
        p.circle(x, y, 7.4, theme::ACCENT);
        if names {
            let (tx, ty) = p.point(x, y);
            p.c.text(tx, ty, 8.0, true, Align::Center, Ink::hex(0x14111f), NAMES[note as usize % 12]);
        }
    }
}

/// Everything that doesn't move.
pub fn back(c: &mut Canvas, m: usize) {
    let [x, y, w, h] = BOX;
    let Some(frame) = rounded(x, y, w, h, 0.0) else { return };
    c.fill_with(&frame, linear(0.0, y, 0.0, y + h, &[(0.0, Ink::hex(0x1b1a1a)), (1.0, Ink::hex(0x101010))]), None);
    // A spotlight on the player.
    let light = [(0.0, Ink(255, 236, 205, 0.13)), (0.5, Ink(255, 236, 205, 0.05)), (1.0, Ink(255, 236, 205, 0.0))];
    c.fill_with(&frame, radial(MIDDLE.0, MIDDLE.1, 460.0, &light, 0.42), None);
    let Some(clip) = c.mask(&frame) else { return };
    let players = players(m);
    for (i, who) in players.iter().enumerate() {
        let mut pen = Pen::new(c, Some(&clip), MIDDLE.0, MIDDLE.1);
        let mut pen = pen.to(who.x, who.y, who.size, who.turn);
        draw(&mut pen, who.solo);
        if who.behind {
            if let Some(b) = bowed(who.solo) {
                b.strings(&mut pen);
            }
            parts(&mut pen, who.solo, None, Some((0.0, 110.0)));
            if players.get(i + 1).is_some_and(|next| !next.behind) {
                c.fill(&frame, Ink(12, 12, 12, 0.6));
            }
        }
    }
}

/// How the instrument is played now.
pub struct Playing<'a> {
    /// The keys that are down, the lowest first.
    pub notes: &'a [u8],
    pub plucked: bool,
    pub phase: f32,
}

/// What moves on every frame.
pub fn motion(c: &mut Canvas, m: usize, now: &Playing) {
    for who in players(m).iter().filter(|who| !who.behind) {
        // In an ensemble only those who have the note play it.
        let notes: Vec<u8> = match MODELS[m].sound {
            Sound::Zones(zones) => now.notes.iter().flat_map(|n| zones(*n).into_iter().flatten()).filter(|l| l.0 == who.model).map(|l| l.1).collect(),
            _ => now.notes.to_vec(),
        };
        let mut pen = Pen::new(c, None, MIDDLE.0, MIDDLE.1);
        let mut pen = pen.to(who.x, who.y, who.size, who.turn);
        if let Some(b) = bowed(who.solo) {
            strings(&mut pen, b, &notes, now.phase, who.size > 0.7);
        }
        let by = if notes.is_empty() { 0.0 } else { 34.0 * (now.phase * 0.05).sin() };
        let reach = if who.size < 0.6 { 90.0 } else { (BOX[3] * 0.5 - 4.0 - who.y.abs()) / who.size };
        parts(&mut pen, who.solo, notes.last().copied(), (!now.plucked).then_some((by, reach)));
        let drum = matches!(&MODELS[who.solo].sound, Sound::Struck(s) if s.fixed.is_some());
        let blown = MODELS[who.solo].is_held() && MODELS[who.solo].name != "Organ";
        // One breath and one skin, however many notes.
        for note in notes.iter().take(if drum || blown { 1 } else { usize::MAX }) {
            for spot in spots(who.solo, *note) {
                show(&mut pen, &spot, now.phase);
            }
        }
    }
}

/// What is under the mouse.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Under {
    Note(u8),
    /// A member of an ensemble.
    Player(usize),
}

pub fn under(m: usize, x: f32, y: f32) -> Option<Under> {
    if !inside(BOX, x, y) {
        return None;
    }
    let ensemble = matches!(MODELS[m].sound, Sound::Zones(_));
    players(m).iter().filter(|who| !who.behind).find_map(|who| {
        let (dx, dy) = (x - MIDDLE.0 - who.x, y - MIDDLE.1 - who.y);
        let (s, k) = (-who.turn * TAU / 360.0).sin_cos();
        let (lx, ly) = ((dx * k - dy * s) / who.size, (dx * s + dy * k) / who.size);
        if ensemble {
            return (lx.abs() < 395.0 && ly.abs() < 95.0).then_some(Under::Player(who.model));
        }
        note_at(who.solo, MODELS[who.model].range, lx, ly).map(Under::Note)
    })
}

/// The note of an instrument at a point of its picture. A section may not go as high as its player.
fn note_at(solo: usize, (low, high): (u8, u8), x: f32, y: f32) -> Option<u8> {
    let model = &MODELS[solo];
    let on = |all: Vec<(u8, [f32; 4])>| {
        let hit = |black: bool| all.iter().find(|(n, b)| is_black(*n) == black && inside(*b, x, y)).map(|b| b.0);
        // White bells hang in front of the black ones, but black keys lie on the white.
        if model.name == "Tubular Bells" { hit(false).or_else(|| hit(true)) } else { hit(true).or_else(|| hit(false)) }
    };
    if let Some(b) = bowed(solo) {
        return b.note(x, y).filter(|n| (low..=high).contains(n));
    }
    match model.name {
        "Xylophone" | "Marimba" | "Vibraphone" | "Glockenspiel" => on(percussion::bars(model.range)),
        "Tubular Bells" => on(percussion::tubes(model.range)),
        "Celesta" => on((low..=high).map(|n| (n, keys::celesta_key(n, model.range))).collect()),
        "Organ" => on((low..=high).map(|n| (n, keys::pipe(n, model.range))).collect()),
        "Piano" | "Harpsichord" => on((low..=high).map(|n| (n, keys::grand_key(n, model.range))).collect()),
        "Harp" => (low..=high)
            .filter(|n| !is_black(*n))
            .map(|n| (n, keys::harp_string(n)))
            .filter(|(_, (sx, y0, y1))| (sx - x).abs() < 8.0 && y > *y0 && y < *y1)
            .min_by(|a, b| (a.1.0 - x).abs().total_cmp(&(b.1.0 - x).abs()))
            .map(|s| s.0),
        "Timpani" => percussion::TIMPANI
            .iter()
            .find(|(tx, r, ..)| (tx - x).abs() < *r && y > percussion::TIMPANI_Y - 24.0)
            .map(|t| ((t.2.max(low) + t.3.min(high)) / 2).clamp(low, high)),
        _ if model.family == Family::Percussion => (x.abs() < 230.0).then_some(60),
        // What is blown or sung has no place for each note: from low on the left to high.
        _ => (x.abs() < 380.0).then(|| low + ((x + 380.0) / 760.0 * (high - low + 1) as f32) as u8),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(m: usize, playing: Option<&[u8]>) -> Vec<u8> {
        let fonts = Fonts::embedded();
        let mut pm = tiny_skia::Pixmap::new(1040, 634).unwrap();
        let mut c = Canvas { pm: &mut pm, scale: 1.0, fonts: &fonts };
        back(&mut c, m);
        if let Some(notes) = playing {
            motion(&mut c, m, &Playing { notes, plucked: false, phase: 7.0 });
        }
        pm.data().to_vec()
    }

    #[test]
    fn every_instrument_has_a_picture_of_its_own() {
        let all: Vec<_> = (0..MODELS.len()).map(|m| picture(m, None)).collect();
        for a in 0..all.len() {
            for b in 0..a {
                assert!(all[a] != all[b], "{} looks like {}", MODELS[a].name, MODELS[b].name);
            }
        }
    }

    #[test]
    fn the_picture_shows_what_is_played_and_stays_in_its_frame() {
        for (m, model) in MODELS.iter().enumerate() {
            let note = (model.range.0 + model.range.1) / 2;
            let (still, played) = (picture(m, Some(&[])), picture(m, Some(&[note])));
            assert!(still != played, "{}", model.name);
            let (top, bottom) = (BOX[1] as usize, (BOX[1] + BOX[3]) as usize);
            for (row, line) in played.chunks(1040 * 4).enumerate().filter(|(row, _)| *row < top || *row >= bottom) {
                assert!(line.iter().all(|v| *v == 0), "{} is drawn on line {row}", model.name);
            }
        }
    }

    #[test]
    fn every_instrument_can_be_played_on_its_picture() {
        for (m, model) in MODELS.iter().enumerate() {
            let mut notes = std::collections::BTreeSet::new();
            let mut others = std::collections::BTreeSet::new();
            for x in (0..1040).step_by(3).map(|x| x as f32) {
                for y in (0..184 * 2).map(|y| BOX[1] + y as f32 * 0.5) {
                    match under(m, x, y) {
                        Some(Under::Note(n)) => drop(notes.insert(n)),
                        Some(Under::Player(p)) => drop(others.insert(p)),
                        None => {}
                    }
                }
            }
            if matches!(model.sound, Sound::Zones(_)) {
                assert_eq!(others.into_iter().collect::<Vec<_>>(), who(m), "{}", model.name);
                continue;
            }
            assert!(!notes.is_empty() && notes.iter().all(|n| (model.range.0..=model.range.1).contains(n)), "{}: {notes:?}", model.name);
            if matches!(model.name, "Xylophone" | "Marimba" | "Vibraphone" | "Glockenspiel" | "Tubular Bells" | "Piano" | "Celesta" | "Organ" | "Flute") {
                assert_eq!(notes.len(), (model.range.1 - model.range.0 + 1) as usize, "{}", model.name);
            }
        }
    }
}
