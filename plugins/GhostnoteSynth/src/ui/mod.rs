//! The window: two orbs made of the waves of the oscillators, the filter, the wobble
//! lane, a page of further controls and a keyboard.

mod art;

use std::cell::RefCell;

use ghostnote_kit::Note;
use ghostnote_kit::edits::Edits;
use ghostnote_kit::params::Values;
use ghostnote_kit::ui::hardware::Finish;
use ghostnote_kit::ui::paint::*;
use ghostnote_kit::ui::{Control, Face, HEIGHT, Kind, Own, Scene, WIDTH, inside};

use crate::dsp::engine::view;
use crate::params::{P, ROUTES};
use art::{Graph, Orb, Pair, Rings};

/// Rows of plates.
const R1: f32 = 48.0;
const H1: f32 = 206.0;
const R2: f32 = R1 + H1 + 8.0;
const H2: f32 = 122.0;
const TABS: f32 = R2 + H2 + 8.0;
const R3: f32 = TABS + 28.0;
const H3: f32 = 128.0;
const KEYS: f32 = R3 + H3 + 8.0;
const HK: f32 = HEIGHT - KEYS;

const RIGHT: f32 = 836.0;
const ORBS: [Orb; 2] = [
    Orb { x: 12.0 + 95.0, y: R1 + H1 * 0.5, colors: art::EMBER, name: "A" },
    Orb { x: 424.0 + 95.0, y: R1 + H1 * 0.5, colors: art::REEF, name: "B" },
];
const POSITIONS: [P; 2] = [P::APosition, P::BPosition];
const TABLE: [P; 2] = [P::ATable, P::BTable];

const FILTER: Graph = Graph::new([19.0, R2 + 8.0, 150.0, H2 - 16.0], 0.0, art::ROSE);
const LANE: [f32; 4] = [534.0, R2 + 12.0, 480.0, 70.0];
const ENVELOPES: [Pair; 2] = [art::EMBER, art::LIME];
const LFOS: [P; 2] = [P::Lfo1Shape, P::Lfo2Shape];
const PAGES: [&str; 4] = ["Envelopes and LFOs", "Routes and macros", "Effects", "Arp and voice"];

/// Parts of the window that aren't controls.
const TAB: u32 = 0;
const ORB: u32 = 1;
const STEP: u32 = 2;
const KEY: u32 = 3;

const FIRST_KEY: i32 = 24;
const WHITES: usize = 36;

#[derive(Default)]
pub struct Orbs {
    page: usize,
    held: Option<Held>,
    /// Pictures of the orbs, which take long to draw.
    rings: RefCell<[Option<Rings>; 2]>,
}

#[derive(Clone, Copy)]
enum Held {
    Orb(usize),
    Step(usize),
    Key(Option<u8>),
}

fn at(p: P, by: usize) -> usize {
    p as usize + by
}

fn knob(id: usize, x: f32, y: f32, w: f32, ink: Ink) -> Control {
    Control { id, area: [x, y, w, 92.0], kind: Kind::Knob(Finish::Flat(ink)) }
}

/// A row of knobs next to each other.
fn knobs(all: &mut Vec<Control>, first: f32, y: f32, w: f32, ink: Ink, ids: &[P]) {
    all.extend(ids.iter().enumerate().map(|(i, p)| knob(*p as usize, first + w * i as f32, y, w, ink)));
}

fn list(id: usize, x: f32, y: f32, w: f32) -> Control {
    Control { id, area: [x, y, w, 21.0], kind: Kind::List }
}

fn route_box(i: usize) -> [f32; 2] {
    [22.0 + 193.0 * (i % 4) as f32, R3 + 5.0 + 61.0 * (i / 4) as f32]
}

fn tab_box(i: usize) -> [f32; 4] {
    [WIDTH * 0.25 * i as f32, TABS - 1.0, WIDTH * 0.25, 24.0]
}

fn step_box(i: usize) -> [f32; 4] {
    let w = LANE[2] / 8.0;
    [LANE[0] + w * i as f32, LANE[1], w, LANE[3]]
}

/// The graphs of a page, each at the top of its section: title, left edge and width of the section,
/// where the graph begins in it, its height, where its curve rests, colours.
type Row = (&'static str, f32, f32, f32, f32, f32, Pair);
const GRAPHS: [&[Row]; 4] = [
    &[
        ("Amp", 12.0, 248.0, 58.0, 38.0, 0.0, art::EMBER),
        ("Mod", 268.0, 248.0, 58.0, 38.0, 0.0, art::LIME),
        ("LFO 1", 524.0, 248.0, 62.0, 72.0, 0.5, art::REEF),
        ("LFO 2", 780.0, 248.0, 62.0, 72.0, 0.5, art::ROSE),
    ],
    &[],
    &[
        ("Distortion", 12.0, 248.0, 84.0, 38.0, 0.5, art::ROSE),
        ("Body", 268.0, 248.0, 58.0, 38.0, 0.0, art::EMBER),
        ("Delay", 524.0, 248.0, 58.0, 38.0, 0.0, art::REEF),
        ("Reverb", 780.0, 248.0, 66.0, 38.0, 0.0, DEEP),
    ],
    &[("Arp", 12.0, 560.0, 54.0, 38.0, 0.0, art::LIME)],
];
const DEEP: Pair = (art::REEF.1, art::REEF.0);

fn graph(page: usize, i: usize) -> Graph {
    let (_, x, w, from, h, rest, colors) = GRAPHS[page][i];
    Graph::new([x + from, R3 + 8.0, w - from - 8.0, h], rest, colors)
}

/// The sections of a page without a graph: title, left edge, width.
fn plates(page: usize) -> &'static [(&'static str, f32, f32)] {
    match page {
        1 => &[("", 12.0, 780.0), ("Macros", 800.0, 228.0)],
        3 => &[("Voice", 580.0, 448.0)],
        _ => &[],
    }
}

/// Where a key is and whether it is a black one.
fn key_box(note: i32) -> ([f32; 4], bool) {
    let w = WIDTH / WHITES as f32;
    let (octave, step) = ((note - FIRST_KEY) / 12, (note - FIRST_KEY) % 12);
    let white = [0, 0, 1, 1, 2, 3, 3, 4, 4, 5, 5, 6][step as usize];
    let black = [1, 3, 6, 8, 10].contains(&step);
    let x = w * (octave * 7 + white) as f32;
    if black { ([x + w * 0.68, KEYS, w * 0.64, HK * 0.6], true) } else { ([x, KEYS, w, HK], false) }
}

fn last_key() -> i32 {
    FIRST_KEY + 12 * (WHITES as i32 / 7)
}

impl Orbs {
    fn keys_down(view: &[f32]) -> impl Iterator<Item = i32> + '_ {
        (0..128).filter(|n| view[view::KEYS + (*n as usize >> 4)] as u32 >> (n & 15) & 1 == 1)
    }
}

impl Face for Orbs {
    fn page(&self, _values: &Values) -> usize {
        self.page
    }

    fn back(&self, c: &mut Canvas, page: usize) {
        art::front(c);
        for y in [ghostnote_kit::ui::TOP - 1.0, R2 - 4.5, TABS - 2.0, R3 - 4.5] {
            art::groove(c, 0.0, y, WIDTH, false);
        }
        // The keys lie in a slot.
        c.rect(0.0, KEYS - 5.0, WIDTH, HEIGHT - KEYS + 5.0, Ink::hex(0x040404));
        art::spill(c, FILTER.at, FILTER.colors.0);
        art::spill(c, LANE, art::LIME.0);
        if page == 0 {
            for (i, row) in GRAPHS[0].iter().enumerate() {
                art::spill(c, graph(0, i).at, row.6.0);
            }
        }
        for (x, w) in [(12.0, 406.0), (424.0, 406.0)] {
            art::section(c, x, R1, w, H1, None);
        }
        for orb in &ORBS {
            art::scope(c, orb);
        }
        art::section(c, RIGHT, R1, 192.0, H1, Some(art::SNOW));
        c.text(RIGHT + 20.0, R1 + 14.0, 10.5, true, Align::Left, theme::TEXT, "Sub, noise, volume");
        art::section(c, 12.0, R2, 406.0, H2, None);
        FILTER.screen(c);
        art::section(c, 424.0, R2, 604.0, H2, Some(art::LIME.0));
        c.text(444.0, R2 + 14.0, 10.5, true, Align::Left, theme::TEXT, "Wobble");
        for (title, x, w) in plates(page) {
            art::section(c, *x, R3, *w, H3, (!title.is_empty()).then_some([art::LIME.0, art::SNOW][page / 3]));
            c.text(x + 20.0, R3 + 14.0, 10.5, true, Align::Left, theme::TEXT, title);
        }
        art::lane(c, LANE);
        for (i, (title, x, w, _, _, _, (ink, _))) in GRAPHS[page].iter().enumerate() {
            art::section(c, *x, R3, *w, H3, Some(*ink));
            c.text(x + 20.0, R3 + 14.0, 10.5, true, Align::Left, theme::TEXT, title);
            graph(page, i).screen(c);
        }
        for (i, name) in PAGES.iter().enumerate() {
            let [x, y, w, h] = tab_box(i);
            art::tab(c, [x, y, w, h], i == page, art::SNOW);
            let ink = if i == page { theme::TEXT_HI } else { theme::TEXT_SUB };
            c.text(x + w * 0.5, y + h * 0.5 - 1.5, 11.5, i == page, Align::Center, ink, name);
        }
        for black in [false, true] {
            for note in FIRST_KEY..=last_key() {
                let (b, is_black) = key_box(note);
                if is_black == black {
                    art::key(c, b, black, None);
                }
            }
        }
        for octave in 0..=WHITES as i32 / 7 {
            let ([x, y, w, h], _) = key_box(FIRST_KEY + octave * 12);
            c.text(x + w * 0.5, y + h - 12.0, 8.5, true, Align::Center, Ink::hex(0x8a8a8a), &format!("C{}", octave + 1));
        }
    }

    fn controls(&self, page: usize) -> Vec<Control> {
        let mut all = Vec::new();
        for (osc, x) in [(0, 12.0), (1, 424.0)] {
            let from = [P::ATable, P::BTable][osc];
            let id = |p: P| from as usize + p as usize - P::ATable as usize;
            all.push(list(id(P::ATable), x + 196.0, R1 + 14.0, 96.0));
            all.push(list(id(P::AWarp), x + 298.0, R1 + 14.0, 88.0));
            for (row, ids) in [
                [P::AWarpAmount, P::AOctave, P::ASemi, P::AFine],
                [P::AVoices, P::ADetune, P::ASpread, P::ALevel],
            ]
            .into_iter()
            .enumerate()
            {
                for (i, p) in ids.into_iter().enumerate() {
                    all.push(knob(id(p), x + 188.0 + 51.0 * i as f32, R1 + 22.0 + 82.0 * row as f32, 51.0, ORBS[osc].colors.0));
                }
            }
        }
        for (i, p) in [P::SubOctave, P::SubShape].into_iter().enumerate() {
            all.push(Control { id: p as usize, area: [RIGHT + [6.0, 58.0][i], R1 + 22.0, [50.0, 68.0][i], 92.0], kind: Kind::Switch { titled: false } });
        }
        all.push(knob(P::SubLevel as usize, RIGHT + 126.0, R1 + 22.0, 58.0, art::SNOW));
        knobs(&mut all, RIGHT + 8.0, R1 + 104.0, 59.0, art::SNOW, &[P::NoiseColor, P::NoiseLevel]);
        all.push(knob(P::Volume as usize, RIGHT + 126.0, R1 + 104.0, 58.0, art::SNOW));

        all.push(list(P::Filter as usize, 182.0, R2 + 10.0, 222.0));
        knobs(&mut all, 174.0, R2 + 24.0, 59.0, art::ROSE.0, &[P::Cutoff, P::Resonance, P::Drive, P::KeyTrack]);

        all.push(list(P::WobbleShape as usize, 440.0, R2 + 30.0, 84.0));
        all.push(list(P::WobbleStep as usize, 440.0, R2 + 58.0, 84.0));
        for i in 0..8 {
            let [x, _, w, _] = step_box(i);
            all.push(list(at(P::Count1, i), x + 2.0, R2 + 90.0, w - 4.0));
        }

        match page {
            0 => {
                knobs(&mut all, 20.0, R3 + 28.0, 58.0, ENVELOPES[0].0, &[P::AmpAttack, P::AmpDecay, P::AmpSustain, P::AmpRelease]);
                knobs(&mut all, 276.0, R3 + 28.0, 58.0, ENVELOPES[1].0, &[P::ModAttack, P::ModDecay, P::ModSustain, P::ModRelease]);
                for (x, first) in [(532.0, P::Lfo1Shape), (788.0, P::Lfo2Shape)] {
                    for i in 0..3 {
                        all.push(list(at(first, i), x + 78.0 * i as f32, R3 + 93.0, 76.0));
                    }
                }
            }
            1 => {
                for i in 0..ROUTES {
                    let [x, y] = route_box(i);
                    all.push(list(at(P::Source1, i * 3), x + 14.0, y + 5.0, 104.0));
                    all.push(list(at(P::Target1, i * 3), x + 14.0, y + 31.0, 104.0));
                    all.push(Control { id: at(P::Amount1, i * 3), area: [x + 122.0, y - 19.0, 58.0, 80.0], kind: Kind::Knob(Finish::Flat(art::LIME.0)) });
                }
                knobs(&mut all, 808.0, R3 + 22.0, 53.0, art::LIME.0, &[P::Macro1, P::Macro2, P::Macro3, P::Macro4]);
            }
            2 => {
                let y = R3 + 28.0;
                all.push(Control { id: P::DistMode as usize, area: [20.0, y, 88.0, 92.0], kind: Kind::Pick });
                knobs(&mut all, 108.0, y, 72.0, art::ROSE.0, &[P::DistDrive, P::DistMix]);
                knobs(&mut all, 276.0, y, 77.0, art::EMBER.0, &[P::Squash, P::Chorus, P::Width]);
                all.push(knob(P::DelayMix as usize, 532.0, y, 72.0, art::REEF.0));
                all.push(Control { id: P::DelayTime as usize, area: [604.0, y, 88.0, 92.0], kind: Kind::Pick });
                all.push(knob(P::DelayFeedback as usize, 692.0, y, 72.0, art::REEF.0));
                knobs(&mut all, 800.0, y, 104.0, art::REEF.1, &[P::ReverbMix, P::ReverbSize]);
            }
            _ => {
                let y = R3 + 28.0;
                for (i, p) in [P::ArpMode, P::ArpRate].into_iter().enumerate() {
                    all.push(Control { id: p as usize, area: [20.0 + 108.0 * i as f32, y, 108.0, 92.0], kind: Kind::Pick });
                }
                knobs(&mut all, 236.0, y, 108.0, art::LIME.0, &[P::ArpOctaves, P::ArpGate, P::ArpSwing]);
                all.push(Control { id: P::Mode as usize, area: [592.0, y - 4.0, 106.0, 92.0], kind: Kind::Switch { titled: false } });
                knobs(&mut all, 698.0, y - 4.0, 106.0, art::SNOW, &[P::Glide, P::BendRange, P::Tune]);
            }
        }
        all
    }

    fn live(&self, id: usize, v: &Values) -> bool {
        let within = |a: P, b: P| (a as usize..=b as usize).contains(&id);
        let is = |p: P| id == p as usize;
        for (osc, first, last) in [(P::ATable, P::AWarp, P::ALevel), (P::BTable, P::BWarp, P::BLevel)] {
            if !within(osc, last) {
                continue;
            }
            let mine = |p: P| osc as usize + p as usize - P::ATable as usize;
            let on = v.plain(mine(P::ALevel)) > 0.0 || self.routed(v, if osc == P::ATable { 5 } else { 9 });
            if id == mine(P::AWarpAmount) {
                return on && v.choice(first) != 0;
            }
            if id == mine(P::ADetune) || id == mine(P::ASpread) {
                return on && v.plain(mine(P::AVoices)) > 1.0;
            }
            return on || id == mine(P::ALevel);
        }
        match id {
            _ if within(P::SubShape, P::SubOctave) => v.plain(P::SubLevel) > 0.0,
            _ if is(P::NoiseColor) => v.plain(P::NoiseLevel) > 0.0 || self.routed(v, 13),
            _ if within(P::Cutoff, P::KeyTrack) => v.choice(P::Filter) != 0,
            _ if is(P::DistDrive) => v.plain(P::DistMix) > 0.0,
            _ if within(P::DelayTime, P::DelayFeedback) => v.plain(P::DelayMix) > 0.0,
            _ if is(P::ReverbSize) => v.plain(P::ReverbMix) > 0.0,
            _ if within(P::ArpRate, P::ArpSwing) => v.choice(P::ArpMode) != 0,
            _ if within(P::Source1, P::Amount8) => {
                let first = P::Source1 as usize + (id - P::Source1 as usize) / 3 * 3;
                id == first || v.choice(first) != 0
            }
            _ => true,
        }
    }

    fn front(&self, c: &mut Canvas, s: &Scene) {
        let mut rings = self.rings.borrow_mut();
        for (i, r) in ORBS.iter().enumerate() {
            r.draw(c, &mut rings[i], s.values.choice(TABLE[i]), self.live(TABLE[i] as usize, s.values));
        }
        let v = s.values;
        let filter = art::response(v);
        FILTER.draw(c, v.choice(P::Filter) != 0, filter);
        for i in 0..8 {
            let (graph, wave) = art::step(step_box(i), v, i);
            graph.draw(c, true, wave);
        }
        for i in 0..GRAPHS[self.page].len() {
            let on = |p: P| v.plain(p) > 0.0;
            let graph = graph(self.page, i);
            match (self.page, i) {
                (0, 0) => graph.draw(c, true, art::envelope(v, P::AmpAttack as usize)),
                (0, 1) => graph.draw(c, true, art::envelope(v, P::ModAttack as usize)),
                (0, _) => graph.draw(c, true, art::lfo(v.choice(LFOS[i - 2]))),
                (2, 0) => graph.draw(c, on(P::DistMix), art::distortion(v)),
                (2, 1) => graph.draw(c, true, art::body(v)),
                (2, 2) => graph.draw(c, on(P::DelayMix), art::echoes(v)),
                (2, _) => graph.draw(c, on(P::ReverbMix), art::tail(v)),
                _ => graph.draw(c, v.choice(P::ArpMode) != 0, art::arp(v)),
            }
        }
        if self.page == 1 {
            for i in 0..ROUTES {
                let [x, y] = route_box(i);
                art::cable(c, x + 4.0, y + 15.0, y + 41.0, s.values.choice(at(P::Source1, i * 3)) != 0);
            }
        }
    }

    fn motion(&mut self, c: &mut Canvas, s: &Scene) {
        let sounding = s.view[view::VOICES] > 0.0;
        for (i, r) in ORBS.iter().enumerate() {
            let set = s.values.get(POSITIONS[i] as usize);
            let now = if sounding { s.view[view::A + i] } else { set };
            let on = self.live(TABLE[i] as usize, s.values);
            let hot = s.hover == Some((ORB, i as i32));
            r.play(c, s.values.choice(TABLE[i]), set, now, on, hot, if sounding { s.phase * 0.02 } else { 0.0 });
        }
        if sounding {
            if s.values.choice(P::Filter) != 0 {
                let at = s.view[view::CUTOFF].clamp(0.0, 1.0);
                FILTER.dot(c, at, art::response(s.values)(at));
            }
            let at = s.view[view::LANE].clamp(0.0, 7.999);
            let i = at as usize;
            let [x, y, w, h] = step_box(i);
            c.round(x + w * 0.5 - 9.0, y + h - 2.6, 18.0, 1.8, 0.9, art::LIME.0);
            c.rect(x + 1.0, y + 1.0, w - 2.0, h - 3.0, art::SNOW.alpha(0.04));
            art::step([x, y, w, h], s.values, i).0.dot(c, at.fract(), s.view[view::WOBBLE]);
            if self.page == 0 {
                for i in 0..2 {
                    graph(0, i).level(c, s.view[view::AMP_ENV + i]);
                    let phase = s.view[view::LFO1 + i];
                    graph(0, i + 2).dot(c, phase, art::lfo(s.values.choice(LFOS[i]))(phase));
                }
            }
        }
        if let Some((STEP, i)) = s.hover {
            let [x, y, w, h] = step_box(i as usize);
            c.rect(x + 1.0, y + 1.0, w - 2.0, h - 2.0, Ink(255, 255, 255, 0.05));
        }
        let down: Vec<i32> = Self::keys_down(s.view).filter(|n| (FIRST_KEY..=last_key()).contains(n)).collect();
        for note in &down {
            let (b, black) = key_box(*note);
            art::key(c, b, black, Some(art::EMBER));
            if !black {
                // Its black neighbours lie over it.
                for n in [note - 1, note + 1] {
                    if n > FIRST_KEY && n <= last_key() && key_box(n).1 {
                        art::key(c, key_box(n).0, true, down.contains(&n).then_some(art::EMBER));
                    }
                }
            }
        }
    }

    fn flat(&self) -> bool {
        true
    }

    fn lively(&self, view: &[f32]) -> bool {
        view[view::VOICES] > 0.0 || view[view::KEYS..].iter().any(|k| *k > 0.0)
    }

    fn motion_boxes(&self) -> Vec<[f32; 4]> {
        vec![[0.0, R1, WIDTH, HEIGHT - R1]]
    }

    fn hit(&self, x: f32, y: f32, _s: &Scene) -> Option<Own> {
        let find = |kind: u32, count: usize, at: &dyn Fn(usize) -> [f32; 4]| (0..count).find(|&i| inside(at(i), x, y)).map(|i| (kind, i as i32));
        if let Some(own) = find(TAB, PAGES.len(), &tab_box).or_else(|| find(STEP, 8, &step_box)) {
            return Some(own);
        }
        if let Some(i) = ORBS.iter().position(|r| (x - r.x).hypot(y - r.y) < art::RADIUS) {
            return Some((ORB, i as i32));
        }
        let mut keys: Vec<i32> = (FIRST_KEY..=last_key()).filter(|n| inside(key_box(*n).0, x, y)).collect();
        keys.sort_by_key(|n| !key_box(*n).1);
        keys.first().map(|n| (KEY, *n))
    }

    fn quiet(&self, own: Own) -> bool {
        own.0 != TAB
    }

    fn press(&mut self, own: Option<Own>, x: f32, y: f32, edits: &Edits) -> bool {
        self.held = match own {
            Some((TAB, i)) => {
                self.page = i as usize;
                None
            }
            Some((ORB, i)) => {
                edits.begin(POSITIONS[i as usize] as usize);
                Some(Held::Orb(i as usize))
            }
            Some((STEP, i)) => {
                edits.begin(at(P::Peak1, i as usize));
                Some(Held::Step(i as usize))
            }
            Some((KEY, _)) => Some(Held::Key(None)),
            _ => None,
        };
        self.drag(own, x, y, edits);
        self.held.is_some()
    }

    fn drag(&mut self, own: Option<Own>, x: f32, y: f32, edits: &Edits) {
        match &mut self.held {
            Some(Held::Orb(i)) => {
                let r = &ORBS[*i];
                edits.set(POSITIONS[*i] as usize, art::position((x - r.x).hypot(y - r.y)));
            }
            Some(Held::Step(i)) => {
                // Drawing across the lane sets one step after the other.
                let now = ((x - LANE[0]) / LANE[2] * 8.0).clamp(0.0, 7.0) as usize;
                if now != *i {
                    edits.end(at(P::Peak1, *i));
                    edits.begin(at(P::Peak1, now));
                    *i = now;
                }
                edits.set(at(P::Peak1, now), 1.0 - (y - LANE[1] - 9.0) / (LANE[3] - 16.0));
            }
            Some(Held::Key(old)) => {
                let new = own.and_then(|(kind, n)| (kind == KEY).then_some(n as u8));
                if new.is_none() || new == *old {
                    return;
                }
                let queue = &edits.shared.from_window;
                if let Some(note) = old.take() {
                    queue.push(Note::Off { note });
                }
                if let Some(note) = new {
                    // Further down the key is louder, as if it were hit harder.
                    let (b, _) = key_box(note as i32);
                    queue.push(Note::On { note, velocity: (0.45 + 0.6 * (y - b[1]) / b[3]).clamp(0.3, 1.0) });
                }
                *old = new;
            }
            None => {}
        }
    }

    fn release(&mut self, edits: &Edits) {
        match self.held.take() {
            Some(Held::Orb(i)) => edits.end(POSITIONS[i] as usize),
            Some(Held::Step(i)) => edits.end(at(P::Peak1, i)),
            Some(Held::Key(Some(note))) => edits.shared.from_window.push(Note::Off { note }),
            _ => {}
        }
    }

    fn wheel(&mut self, own: Own, notches: f32, edits: &Edits) -> bool {
        let (id, by) = match own {
            (ORB, i) => (POSITIONS[i as usize] as usize, 0.03),
            (STEP, i) => (at(P::Peak1, i as usize), 0.05),
            _ => return false,
        };
        edits.once(id, (edits.shared.values.get(id) + notches * by).clamp(0.0, 1.0));
        true
    }
}

impl Orbs {
    /// Whether a route with some amount leads to a target.
    fn routed(&self, v: &Values, target: usize) -> bool {
        (0..ROUTES).any(|i| {
            let first = P::Source1 as usize + i * 3;
            v.choice(first) != 0 && v.choice(first + 1) == target && v.plain(first + 2) != 0.0
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::{COUNTS, PARAMS, STEPS};

    #[test]
    fn every_parameter_has_exactly_one_control_and_nothing_overlaps() {
        let face = Orbs::default();
        let mut seen = vec![0; PARAMS.len()];
        for p in POSITIONS {
            seen[p as usize] += 1;
        }
        for i in 0..8 {
            seen[at(P::Peak1, i)] += 1;
        }
        let shared = face.controls(9).iter().map(|c| c.id).filter(|id| face.controls(0).iter().any(|c| c.id == *id)).collect::<Vec<_>>();
        for page in 0..PAGES.len() {
            let all = face.controls(page);
            for c in all.iter().filter(|c| page == 0 || !shared.contains(&c.id)) {
                seen[c.id] += 1;
            }
            for (i, a) in all.iter().enumerate() {
                let [x, y, w, h] = a.area;
                assert!(x >= 12.0 && x + w <= WIDTH - 12.0 && y + h <= KEYS + 8.0, "{}", PARAMS[a.id].name);
                for b in &all[..i] {
                    let [bx, by, bw, bh] = b.area;
                    // Knobs only react below their first 18 units.
                    let top = |c: &Control| c.area[1] + if matches!(c.kind, Kind::List) { 0.0 } else { 18.0 };
                    let apart = x + w <= bx + 0.1 || bx + bw <= x + 0.1 || y + h <= top(b) + 6.1 || by + bh <= top(a) + 6.1;
                    assert!(apart, "{} and {}", PARAMS[a.id].name, PARAMS[b.id].name);
                }
            }
        }
        for (n, p) in seen.iter().zip(&PARAMS) {
            assert_eq!(*n, 1, "{}", p.name);
        }
        assert_eq!((COUNTS.len(), STEPS.len()), (9, 4));
    }
}
