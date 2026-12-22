//! The window: a tab for each guitar, its strings to play on, and the controls.

pub mod guitar;

use ghostnote_kit::Note;
use ghostnote_kit::edits::Edits;
use ghostnote_kit::params::{Range, Values};
use ghostnote_kit::ui::hardware::{self, Finish};
use ghostnote_kit::ui::paint::*;
use ghostnote_kit::ui::{Control, Face, Kind, Own, Scene, WIDTH, inside};

use crate::dsp::engine::StringView;
use crate::dsp::model::{BodyKind, MODELS, Model};
use crate::params::{P, PARAMS};

const ROW: f32 = 104.0;
const TABS_Y: f32 = 50.0;
const TABS_H: f32 = 28.0;

struct Panel {
    title: &'static str,
    x: f32,
    y: f32,
    w: f32,
    cells: &'static [P],
}

/// The knobs on the amp.
const AMP: [P; 6] = [P::Gain, P::Bass, P::Mid, P::Treble, P::Presence, P::AmpLevel];

const R1: f32 = 298.0;
const R2: f32 = R1 + ROW + 8.0;
const R3: f32 = R2 + ROW + 8.0;

const PANELS: [Panel; 5] = [
    Panel { title: "Strings", x: 12.0, y: R1, w: 1016.0, cells: &[
        P::Pickup, P::Tone, P::Body, P::PickPosition, P::PickHardness, P::PickNoise, P::Sustain, P::StringAge, P::PalmMute,
        P::SoftMute, P::Release, P::Resonance,
    ] },
    Panel { title: "Amp", x: 12.0, y: R2, w: 674.0, cells: &[
        P::Amp, P::Gain, P::Bass, P::Mid, P::Treble, P::Presence, P::AmpLevel, P::Cabinet,
    ] },
    Panel { title: "Output", x: 694.0, y: R2, w: 334.0, cells: &[P::DoubleTrack, P::Width, P::Tuning, P::Tune, P::Volume] },
    Panel { title: "Playing", x: 12.0, y: R3, w: 472.0, cells: &[
        P::Mode, P::Glide, P::Strum, P::StrumDirection, P::VibratoDepth, P::VibratoRate,
    ] },
    Panel { title: "Effects", x: 492.0, y: R3, w: 536.0, cells: &[
        P::Compressor, P::Chorus, P::DelayMix, P::DelayTime, P::DelayFeedback, P::ReverbMix, P::ReverbSize,
    ] },
];

/// What the mouse can be over besides the controls: a string by its number, with a fret, or a tab.
const TAB: u32 = 6;

fn tab_box(i: usize) -> [f32; 4] {
    let w = (WIDTH - 24.0) / MODELS.len() as f32;
    [12.0 + w * i as f32, TABS_Y, w, TABS_H]
}

fn cells() -> impl Iterator<Item = (P, [f32; 4])> {
    PANELS.iter().flat_map(|p| {
        let w = (p.w - 12.0) / p.cells.len() as f32;
        p.cells.iter().enumerate().map(move |(i, id)| (*id, [p.x + 6.0 + w * i as f32, p.y, w, ROW]))
    })
}

fn kind(p: P) -> Kind {
    match PARAMS[p as usize].range {
        Range::Choice(names) if names.len() > 4 => Kind::Step,
        // The amp's own list needs no title besides the panel's.
        Range::Choice(_) => Kind::Switch { titled: p != P::Amp },
        _ if matches!(p, P::Bass | P::Mid | P::Treble | P::Presence) => Kind::Knob(Finish::Centred),
        _ if AMP.contains(&p) => Kind::Knob(Finish::Metal),
        _ => Kind::Knob(Finish::Black),
    }
}

fn picked(v: &Values) -> usize {
    v.choice(P::Guitar).min(MODELS.len() - 1)
}

/// The guitar as it is tuned now.
fn model(v: &Values) -> Model {
    MODELS[picked(v)].tuned(v.choice(P::Tuning))
}

/// A pick held over the strings.
#[derive(Default)]
struct Strum {
    at: Option<Own>,
    note: Option<u8>,
}

#[derive(Default)]
pub struct Guitar {
    strum: Strum,
}

impl Face for Guitar {
    fn back(&self, c: &mut Canvas, page: usize) {
        guitar::draw(c, page);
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
        let is = |p: P| id == p as usize;
        if is(P::Body) {
            model.body != BodyKind::Solid
        } else if is(P::Gain) {
            v.choice(P::Amp) != 0
        } else if is(P::Glide) {
            v.choice(P::Mode) == 1
        } else if is(P::Strum) || is(P::StrumDirection) {
            v.choice(P::Mode) == 0
        } else if is(P::Width) {
            v.choice(P::DoubleTrack) == 1 || (v.choice(P::Amp) == 0 && (model.is_acoustic() || model.body != BodyKind::Solid))
        } else if is(P::DelayTime) || is(P::DelayFeedback) {
            v.plain(P::DelayMix) > 0.0
        } else if is(P::ReverbSize) {
            v.plain(P::ReverbMix) > 0.0
        } else if is(P::VibratoRate) {
            v.plain(P::VibratoDepth) > 0.0
        } else {
            true
        }
    }

    fn front(&self, c: &mut Canvas, s: &Scene) {
        let now = picked(s.values);
        for (i, m) in MODELS.iter().enumerate() {
            let [x, y, w, h] = tab_box(i);
            let hot = s.hover == Some((TAB, i as i32));
            if i == now {
                c.round(x + 2.0, y, w - 4.0, h, 7.0, Ink(255, 255, 255, 0.12));
            } else if hot {
                c.round(x + 2.0, y, w - 4.0, h, 7.0, Ink(255, 255, 255, 0.05));
            }
            let ink = if i == now { theme::TEXT_HI } else if hot { theme::TEXT } else { theme::TEXT_SUB };
            c.text(x + w * 0.5, y + h * 0.5, 12.0, i == now, Align::Center, ink, m.name);
        }
    }

    fn motion(&mut self, c: &mut Canvas, s: &Scene) {
        let fret = s.hover.filter(|own| own.0 != TAB).map(|(string, fret)| (string as usize, fret));
        guitar::draw_strings(c, &model(s.values), &StringView::read(s.view), s.phase, fret);
    }

    fn lively(&self, view: &[f32]) -> bool {
        StringView::read(view).iter().any(|s| s.level > 1e-4 || s.fret.is_some())
    }

    fn motion_boxes(&self) -> Vec<[f32; 4]> {
        vec![[0.0, guitar::Y, WIDTH, guitar::H]]
    }

    fn hit(&self, x: f32, y: f32, s: &Scene) -> Option<Own> {
        if let Some(i) = (0..MODELS.len()).find(|&i| inside(tab_box(i), x, y)) {
            return Some((TAB, i as i32));
        }
        guitar::hit(picked(s.values), x, y).map(|(string, fret)| (string as u32, fret))
    }

    fn quiet(&self, own: Own) -> bool {
        own.0 != TAB
    }

    fn press(&mut self, at: Option<Own>, x: f32, y: f32, edits: &Edits) -> bool {
        if let Some((TAB, i)) = at {
            let p = P::Guitar as usize;
            edits.once(p, PARAMS[p].normalized(i as f32));
            return false;
        }
        // A strum starts beside the strings as often as on one.
        if !(guitar::Y..guitar::Y + guitar::H).contains(&y) {
            return false;
        }
        self.strum = Strum::default();
        self.drag(at, x, y, edits);
        true
    }

    /// Every new string or fret that the pick reaches is played.
    fn drag(&mut self, at: Option<Own>, _x: f32, _y: f32, edits: &Edits) {
        let Some((string, fret)) = at.filter(|own| own.0 != TAB && Some(*own) != self.strum.at) else { return };
        self.release(edits);
        let note = model(&edits.shared.values).open[string as usize] + fret as u8;
        edits.shared.from_window.push(Note::On { note, velocity: 0.8 });
        self.strum = Strum { at, note: Some(note) };
    }

    fn release(&mut self, edits: &Edits) {
        if let Some(note) = self.strum.note.take() {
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

    #[test]
    fn every_parameter_has_exactly_one_control() {
        let mut seen = vec![0; PARAMS.len()];
        for (p, cell) in cells() {
            seen[p as usize] += 1;
            assert!(cell[0] >= 0.0 && cell[0] + cell[2] <= WIDTH && cell[1] + cell[3] <= HEIGHT);
        }
        seen[P::Guitar as usize] += 1; // the tabs
        for (n, p) in seen.iter().zip(&PARAMS) {
            assert_eq!(*n, 1, "{}", p.name);
        }
    }

    #[test]
    fn a_strum_plays_every_string_once_and_lets_it_go() {
        let shared = Arc::new(Shared::new(ABOUT.params, ABOUT.view));
        let mut e = Editor::new(&ABOUT, Edits { shared: Arc::clone(&shared), handler: Default::default() }, Fonts::embedded(), None);
        e.mouse_down(300.0, guitar::Y + 1.0);
        for y in 1..guitar::H as i32 {
            e.mouse_move(300.0, guitar::Y + y as f32, false);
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
        assert_eq!(on.len(), 6);
        assert_eq!(on, off);
    }

    #[test]
    fn a_click_on_a_tab_picks_the_guitar() {
        let shared = Arc::new(Shared::new(ABOUT.params, ABOUT.view));
        let mut e = Editor::new(&ABOUT, Edits { shared: Arc::clone(&shared), handler: Default::default() }, Fonts::embedded(), None);
        for i in (0..MODELS.len()).rev() {
            let [x, y, ..] = tab_box(i);
            e.mouse_down(x + 9.0, y + 9.0);
            e.mouse_up();
            assert_eq!(shared.values.choice(P::Guitar), i);
        }
    }
}
