//! The window: the instruments by family, a picture of the one that is chosen to play on, how it is
//! played, a keyboard and the controls.

pub mod picture;
pub mod stage;

use ghostnote_kit::Note;
use ghostnote_kit::edits::Edits;
use ghostnote_kit::params::{Range, Values};
use ghostnote_kit::ui::hardware::{self, Finish};
use ghostnote_kit::ui::paint::*;
use ghostnote_kit::ui::{Control, Face, Kind, Own, Scene, WIDTH, inside};

use picture::Under;

use crate::dsp::engine::{keys_down, switched};
use crate::dsp::model::{FAMILIES, Family, MODELS, Sound};
use crate::params::{ARTICULATION_NAMES, P, PARAMS};

const ROW: f32 = 104.0;
const TABS_Y: f32 = 50.0;
const TABS_H: f32 = 27.0;
/// The instruments of the open family.
const ROW_Y: f32 = 80.0;
const ROW_H: f32 = 23.0;
/// The articulations.
const STRIP: [f32; 4] = [12.0, 298.0, 1016.0, 24.0];

struct Panel {
    title: &'static str,
    x: f32,
    y: f32,
    w: f32,
    cells: &'static [P],
}

const R1: f32 = 410.0;
const R2: f32 = R1 + ROW + 8.0;

const PANELS: [Panel; 5] = [
    Panel { title: "Playing", x: 12.0, y: R1, w: 784.0, cells: &[
        P::Dynamics, P::Velocity, P::Attack, P::Release, P::Vibrato, P::VibratoRate, P::Noise, P::Looseness, P::Mode, P::Glide,
    ] },
    Panel { title: "Percussion", x: 804.0, y: R1, w: 224.0, cells: &[P::Hardness, P::Ring, P::TremoloRate] },
    Panel { title: "Hall", x: 12.0, y: R2, w: 428.0, cells: &[P::Seating, P::Distance, P::ReverbMix, P::ReverbSize] },
    Panel { title: "Keys", x: 448.0, y: R2, w: 130.0, cells: &[P::Keyswitches] },
    Panel { title: "Output", x: 586.0, y: R2, w: 442.0, cells: &[P::Low, P::High, P::Tune, P::Volume] },
];

/// What the mouse can be over besides the controls, with its number.
const FAMILY: u32 = 0;
const INSTRUMENT: u32 = 1;
const ARTICULATION: u32 = 2;
const KEY: u32 = 3;

fn tab_box(i: usize) -> [f32; 4] {
    let w = (WIDTH - 24.0) / FAMILIES.len() as f32;
    [12.0 + w * i as f32, TABS_Y, w, TABS_H]
}

fn articulation_box(i: usize) -> [f32; 4] {
    let w = STRIP[2] / ARTICULATION_NAMES.len() as f32;
    [STRIP[0] + w * i as f32, STRIP[1] + 2.0, w, STRIP[3] - 4.0]
}

/// The instruments of a family beside each other, longer names with more room.
fn row(family: usize) -> Vec<(usize, [f32; 4])> {
    let share = |m: usize| MODELS[m].name.len() as f32 + 4.0;
    let unit = (WIDTH - 24.0) / members(family).map(share).sum::<f32>();
    let mut x = 12.0;
    members(family)
        .map(|m| {
            let w = share(m) * unit;
            x += w;
            (m, [x - w, ROW_Y, w, ROW_H])
        })
        .collect()
}

fn members(family: usize) -> impl Iterator<Item = usize> {
    (0..MODELS.len()).filter(move |&i| MODELS[i].family == FAMILIES[family].0)
}

fn family_of(model: usize) -> usize {
    FAMILIES.iter().position(|(f, _)| *f == MODELS[model].family).unwrap_or(0)
}

fn cells() -> impl Iterator<Item = (P, [f32; 4])> {
    PANELS.iter().flat_map(|p| {
        let w = (p.w - 12.0) / p.cells.len() as f32;
        p.cells.iter().enumerate().map(move |(i, id)| (*id, [p.x + 6.0 + w * i as f32, p.y, w, ROW]))
    })
}

fn kind(p: P) -> Kind {
    match PARAMS[p as usize].range {
        Range::Choice(_) => Kind::Switch { titled: false },
        _ if matches!(p, P::Low | P::High) => Kind::Knob(Finish::Centred),
        _ => Kind::Knob(Finish::Black),
    }
}

fn picked(v: &Values) -> usize {
    v.choice(P::Instrument).min(MODELS.len() - 1)
}

/// A name that can be chosen, one of several.
fn name(c: &mut Canvas, [x, y, w, h]: [f32; 4], size: f32, now: bool, hot: bool, text: &str) {
    if now || hot {
        c.round(x + 2.0, y, w - 4.0, h, 7.0, Ink(255, 255, 255, if now { 0.13 } else { 0.05 }));
    }
    let ink = if now { theme::TEXT_HI } else if hot { theme::TEXT } else { theme::TEXT_SUB };
    c.text(x + w * 0.5, y + h * 0.5, size, now, Align::Center, ink, text);
}

#[derive(Default)]
pub struct Stage {
    /// The family that was opened, and the instrument at that time: another one brings its own.
    opened: Option<(usize, usize)>,
    /// The key held down with the mouse.
    note: Option<u8>,
}

impl Stage {
    fn family(&self, v: &Values) -> usize {
        let now = picked(v);
        self.opened.filter(|(_, then)| *then == now).map_or_else(|| family_of(now), |(family, _)| family)
    }
}

impl Face for Stage {
    fn back(&self, c: &mut Canvas, page: usize) {
        picture::back(c, page);
        stage::back(c);
        let [x, y, w, h] = STRIP;
        hardware::glass(c, x, y, w, h, 5.0);
        for p in &PANELS {
            hardware::plate(c, p.x, p.y, p.w, ROW);
            c.text(p.x + 20.0, p.y + 13.0, 10.5, true, Align::Left, theme::TEXT, p.title);
        }
    }

    fn page(&self, v: &Values) -> usize {
        picked(v)
    }

    fn controls(&self, _page: usize) -> Vec<Control> {
        cells().map(|(p, area)| Control { id: p as usize, area, kind: kind(p) }).collect()
    }

    fn live(&self, id: usize, v: &Values) -> bool {
        let model = &MODELS[picked(v)];
        let mixed = matches!(model.sound, Sound::Zones(_));
        let articulation = ARTICULATION_NAMES[v.choice(P::Articulation)];
        let plucked = articulation == "Pizzicato" && model.family == Family::Strings;
        let held = (model.is_held() || mixed) && !plucked;
        let is = |p: P| id == p as usize;
        // Keys can switch to every articulation, so what depends on one stays usable with them.
        let by_key = v.choice(P::Keyswitches) == 1;
        if is(P::Vibrato) || is(P::Attack) || is(P::Mode) {
            held
        } else if is(P::VibratoRate) {
            held && v.plain(P::Vibrato) > 0.0
        } else if is(P::Glide) {
            held && v.choice(P::Mode) == 1
        } else if is(P::Hardness) || is(P::Ring) {
            !held || mixed
        } else if is(P::TremoloRate) {
            by_key || matches!(articulation, "Tremolo" | "Swell")
        } else if is(P::ReverbSize) {
            v.plain(P::ReverbMix) > 0.0
        } else {
            true
        }
    }

    fn front(&self, c: &mut Canvas, s: &Scene) {
        let (family, now) = (self.family(s.values), picked(s.values));
        for (i, (_, title)) in FAMILIES.iter().enumerate() {
            name(c, tab_box(i), 12.0, i == family, s.hover == Some((FAMILY, i as i32)), title);
        }
        for (m, area) in row(family) {
            name(c, area, 10.5, m == now, s.hover == Some((INSTRUMENT, m as i32)), MODELS[m].name);
        }
        let hot = s.hover.filter(|own| own.0 == INSTRUMENT).map(|own| own.1 as usize);
        stage::draw(c, family, now, hot);
    }

    fn motion(&mut self, c: &mut Canvas, s: &Scene) {
        let now = switched(s.view).unwrap_or_else(|| s.values.choice(P::Articulation));
        for (i, text) in ARTICULATION_NAMES.iter().enumerate() {
            name(c, articulation_box(i), 11.5, i == now, s.hover == Some((ARTICULATION, i as i32)), text);
        }
        let hover = s.hover.filter(|own| own.0 == KEY).map(|own| own.1 as u8);
        let down: Vec<u8> = keys_down(s.view).collect();
        let model = picked(s.values);
        stage::draw_keys(c, MODELS[model].range, &down, hover);
        let plucked = ARTICULATION_NAMES[now] == "Pizzicato";
        picture::motion(c, model, &picture::Playing { notes: &down, plucked, phase: s.phase });
    }

    fn lively(&self, view: &[f32]) -> bool {
        view.iter().any(|v| *v > 0.0)
    }

    fn motion_boxes(&self) -> Vec<[f32; 4]> {
        vec![picture::BOX, STRIP, stage::KEYS]
    }

    fn hit(&self, x: f32, y: f32, s: &Scene) -> Option<Own> {
        if let Some(i) = (0..FAMILIES.len()).find(|&i| inside(tab_box(i), x, y)) {
            return Some((FAMILY, i as i32));
        }
        let family = self.family(s.values);
        let listed = row(family).into_iter().find(|(_, area)| inside(*area, x, y)).map(|(m, _)| m);
        if let Some(m) = listed.or_else(|| stage::seat_at(family, x, y)) {
            return Some((INSTRUMENT, m as i32));
        }
        if let Some(i) = (0..ARTICULATION_NAMES.len()).find(|&i| inside(articulation_box(i), x, y)) {
            return Some((ARTICULATION, i as i32));
        }
        match picture::under(picked(s.values), x, y) {
            Some(Under::Player(m)) => Some((INSTRUMENT, m as i32)),
            Some(Under::Note(n)) => Some((KEY, n as i32)),
            None => stage::key_at(x, y).map(|n| (KEY, n as i32)),
        }
    }

    fn quiet(&self, own: Own) -> bool {
        matches!(own.0, KEY | ARTICULATION)
    }

    fn press(&mut self, at: Option<Own>, x: f32, y: f32, edits: &Edits) -> bool {
        let choose = |p: P, i: i32| edits.once(p as usize, PARAMS[p as usize].normalized(i as f32));
        match at {
            Some((FAMILY, i)) => self.opened = Some((i as usize, picked(&edits.shared.values))),
            Some((INSTRUMENT, i)) => choose(P::Instrument, i),
            Some((ARTICULATION, i)) => choose(P::Articulation, i),
            Some((KEY, _)) => {
                self.drag(at, x, y, edits);
                return true;
            }
            _ => {}
        }
        false
    }

    /// Moves the finger that holds a key down to another one.
    fn drag(&mut self, at: Option<Own>, _x: f32, _y: f32, edits: &Edits) {
        let Some((KEY, n)) = at else { return };
        let n = n as u8;
        if self.note == Some(n) {
            return;
        }
        // The new one first, so that legato slides.
        edits.shared.from_window.push(Note::On { note: n, velocity: 0.75 });
        self.release(edits);
        self.note = Some(n);
    }

    fn release(&mut self, edits: &Edits) {
        if let Some(note) = self.note.take() {
            edits.shared.from_window.push(Note::Off { note });
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ghostnote_kit::shared::Shared;
    use ghostnote_kit::ui::{Editor, HEIGHT};

    use super::*;
    use crate::ABOUT;

    fn editor() -> (Arc<Shared>, Editor) {
        let shared = Arc::new(Shared::new(ABOUT.params, ABOUT.view));
        let edits = Edits { shared: Arc::clone(&shared), handler: Default::default() };
        (shared, Editor::new(&ABOUT, edits, Fonts::embedded(), None))
    }

    fn click(e: &mut Editor, b: [f32; 4]) {
        e.mouse_down(b[0] + b[2] * 0.5, b[1] + b[3] * 0.5);
        e.mouse_up();
        e.tick();
    }

    #[test]
    fn every_parameter_has_exactly_one_control() {
        let mut seen = vec![0; PARAMS.len()];
        for (p, cell) in cells() {
            seen[p as usize] += 1;
            assert!(cell[0] >= 0.0 && cell[0] + cell[2] <= WIDTH && cell[1] + cell[3] <= HEIGHT);
        }
        seen[P::Instrument as usize] += 1; // the list
        seen[P::Articulation as usize] += 1; // the strip
        for (n, p) in seen.iter().zip(&PARAMS) {
            assert_eq!(*n, 1, "{}", p.name);
        }
    }

    #[test]
    fn every_instrument_and_articulation_can_be_clicked() {
        let (shared, mut e) = editor();
        let mut clicked = 0;
        for f in 0..FAMILIES.len() {
            for (m, area) in row(f) {
                click(&mut e, tab_box(f));
                click(&mut e, area);
                assert_eq!(shared.values.choice(P::Instrument), m);
                clicked += 1;
            }
        }
        assert_eq!(clicked, MODELS.len());
        for i in (0..ARTICULATION_NAMES.len()).rev() {
            click(&mut e, articulation_box(i));
            assert_eq!(shared.values.choice(P::Articulation), i);
        }
    }

    #[test]
    fn a_finger_drawn_over_the_keys_plays_each_and_lets_it_go() {
        let (shared, mut e) = editor();
        let y = stage::KEYS[1] + stage::KEYS[3] - 5.0;
        e.mouse_down(300.0, y);
        for x in 300..400 {
            e.mouse_move(x as f32, y, false);
        }
        e.mouse_up();
        let (mut on, mut off) = (Vec::new(), Vec::new());
        while let Some(note) = shared.from_window.pop() {
            match note {
                Note::On { note, .. } => on.push(note),
                Note::Off { note } => off.push(note),
                _ => {}
            }
        }
        assert!(on.len() >= 5);
        assert_eq!(on, off);
    }
}
