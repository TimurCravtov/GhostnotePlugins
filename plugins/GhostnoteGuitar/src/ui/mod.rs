//! The plugin's window: layout, drawing and mouse handling, independent of the platform.
//! `window` puts it on screen.

mod covers;
pub mod guitar;
mod hardware;
pub mod paint;
pub mod picker;
#[cfg(windows)]
mod dialogs;
#[cfg(windows)]
pub mod window;

use std::path::Path;

use tiny_skia::Pixmap;

use crate::dsp::engine::{Note, StringView};
use crate::dsp::model::{MODELS, Model};
use crate::params::{P, PARAMS, Range};
use crate::edits::Edits;
use crate::presets::{self, PLUGIN, Preset};
use hardware::{Finish, Knobs, Touch};
use paint::*;
use picker::{Button, Id, Picker, Spot};

/// Window size in unscaled units.
pub const WIDTH: f32 = 1040.0;
pub const HEIGHT: f32 = 634.0;

const ROW: f32 = 104.0;
/// Knobs turn from 7 o'clock to 5 o'clock.
const A0: f32 = std::f32::consts::PI * 0.75;
const SWEEP: f32 = std::f32::consts::PI * 1.5;
const PRESET_BOX: [f32; 4] = [WIDTH * 0.5 - 130.0, 10.0, 260.0, 28.0];
/// Side of the sleeve in the preset box.
const SMALL: f32 = 22.0;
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

/// Something the mouse can be over.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Target {
    Knob(usize),
    /// One option of a choice.
    Option(usize, usize),
    /// Steps a long choice (delay time) by one.
    Step(usize, i32),
    PresetMenu,
    PresetStep(i32),
    /// Something in the open preset picker.
    Picker(Spot),
    /// Anywhere outside the open preset picker.
    MenuBackdrop,
    Fret(usize, i32),
}

/// What a press started, until the button is released.
enum Drag {
    Knob { id: usize, y: f32, value: f32 },
    Scroll { y: f32 },
    /// Buttons act when the mouse is released on them.
    Press(Button),
    Strum { at: Option<(usize, i32)>, note: Option<u8> },
}

pub struct Editor {
    edits: Edits,
    fonts: Fonts,
    preset: Option<Id>,
    menu: bool,
    picker: Picker,
    request: Option<Button>,
    hover: Option<Target>,
    drag: Option<Drag>,
    phase: f32,
    /// Layers, redrawn only when what they show changes.
    wood: Option<(usize, f32, Pixmap)>,
    knobs: Option<Knobs>,
    /// The small sleeve in the header.
    small: Option<(String, f32, Pixmap)>,
    /// The darkened window behind the open picker.
    backdrop: Option<Pixmap>,
    still: Option<Pixmap>,
    frame: Option<Pixmap>,
    seen: [f32; crate::params::COUNT],
    strings: [StringView; 6],
    meter: [f32; 2],
    /// The panels have to be drawn again.
    stale: bool,
    /// Only what is drawn on every frame has changed.
    moved: bool,
}

/// Which part of the window changed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Changed {
    Nothing,
    /// Only the strings and the meter.
    Motion,
    All,
}

fn inside(b: [f32; 4], x: f32, y: f32) -> bool {
    x >= b[0] && x < b[0] + b[2] && y >= b[1] && y < b[1] + b[3]
}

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

fn options(p: P) -> Option<&'static [&'static str]> {
    match PARAMS[p as usize].range {
        Range::Choice(names) => Some(names),
        _ => None,
    }
}

/// Boxes of a choice's options. Short lists have their label below, like a knob; lists of four
/// fill the panel and have it on top.
fn option_box(cell: [f32; 4], count: usize, i: usize) -> [f32; 4] {
    let (h, middle) = if count > 3 { (18.0, 60.0) } else { (17.5, 47.0) };
    let top = cell[1] + middle - h * count as f32 * 0.5;
    [cell[0] + 6.0, top + h * i as f32, cell[2] - 12.0, h - 1.5]
}

fn step_box(cell: [f32; 4], dir: i32) -> [f32; 4] {
    let mid = cell[0] + cell[2] * 0.5;
    [if dir < 0 { mid - 24.0 } else { mid + 1.0 }, cell[1] + 50.0, 23.0, 17.0]
}

impl Editor {
    /// `folder` holds the player's presets. Without one they are forgotten with the window.
    pub fn new(edits: Edits, fonts: Fonts, folder: Option<&Path>) -> Self {
        let picker = Picker::new(folder);
        let preset = picker.matching(&edits.shared.values);
        Self {
            edits,
            fonts,
            preset,
            menu: false,
            picker,
            request: None,
            hover: None,
            drag: None,
            phase: 0.0,
            wood: None,
            knobs: None,
            small: None,
            backdrop: None,
            still: None,
            frame: None,
            seen: [f32::NAN; crate::params::COUNT],
            strings: Default::default(),
            meter: [0.0; 2],
            stale: true,
            moved: false,
        }
    }

    fn value(&self, id: usize) -> f32 {
        self.edits.shared.values.get(id)
    }

    fn guitar(&self) -> usize {
        self.edits.shared.values.choice(P::Guitar).min(MODELS.len() - 1)
    }

    /// The guitar on screen, tuned the way it is played.
    fn model(&self) -> Model {
        MODELS[self.guitar()].tuned(self.edits.shared.values.choice(P::Tuning))
    }

    /// Whether a control does anything with the current guitar and amp.
    fn live(&self, p: P) -> bool {
        let v = &self.edits.shared.values;
        let model = &MODELS[self.guitar()];
        match p {
            P::Body => model.body != crate::dsp::model::BodyKind::Solid,
            P::Gain => v.choice(P::Amp) != 0,
            P::Glide => v.choice(P::Mode) == 1,
            P::Strum | P::StrumDirection => v.choice(P::Mode) == 0,
            P::Width => v.choice(P::DoubleTrack) == 1 || (v.choice(P::Amp) == 0 && (model.is_acoustic() || self.live(P::Body))),
            P::DelayTime | P::DelayFeedback => v.plain(P::DelayMix) > 0.0,
            P::ReverbSize => v.plain(P::ReverbMix) > 0.0,
            P::VibratoRate => v.plain(P::VibratoDepth) > 0.0,
            _ => true,
        }
    }

    pub fn target(&self, x: f32, y: f32) -> Option<Target> {
        if self.menu {
            return Some(self.picker.hit(x, y).map_or(Target::MenuBackdrop, Target::Picker));
        }
        let [bx, by, bw, bh] = PRESET_BOX;
        if inside([bx, by, 28.0, bh], x, y) {
            return Some(Target::PresetStep(-1));
        }
        if inside([bx + bw - 28.0, by, 28.0, bh], x, y) {
            return Some(Target::PresetStep(1));
        }
        if inside(PRESET_BOX, x, y) {
            return Some(Target::PresetMenu);
        }
        if let Some(i) = (0..MODELS.len()).find(|&i| inside(tab_box(i), x, y)) {
            return Some(Target::Option(P::Guitar as usize, i));
        }
        if let Some((s, f)) = guitar::hit(self.guitar(), x, y) {
            return Some(Target::Fret(s, f));
        }
        let (p, cell) = cells().find(|(_, c)| inside(*c, x, y))?;
        let id = p as usize;
        match options(p) {
            None => (y > cell[1] + 18.0).then_some(Target::Knob(id)),
            Some(names) if names.len() > 4 => {
                [-1, 1].into_iter().find(|&d| inside(step_box(cell, d), x, y)).map(|d| Target::Step(id, d))
            }
            Some(names) => (0..names.len()).find(|&i| inside(option_box(cell, names.len(), i), x, y)).map(|i| Target::Option(id, i)),
        }
    }

    pub fn mouse_down(&mut self, x: f32, y: f32) {
        self.stale = true;
        let target = self.target(x, y);
        self.hover = target;
        match target {
            Some(Target::Knob(id)) => {
                self.edits.begin(id);
                self.drag = Some(Drag::Knob { id, y, value: self.value(id) });
            }
            Some(Target::Option(id, i)) => self.edits.once(id, PARAMS[id].normalized(i as f32)),
            Some(Target::Step(id, d)) => self.nudge(id, d as f32),
            Some(Target::PresetMenu) => self.open_menu(),
            Some(Target::MenuBackdrop) => self.menu = false,
            Some(Target::PresetStep(d)) => {
                if let Some(next) = self.picker.step(self.preset, d) {
                    self.load(next);
                }
            }
            Some(Target::Picker(spot)) => match spot {
                Spot::Preset(id) => {
                    self.menu = false;
                    self.load(id);
                }
                Spot::Button(b) => self.drag = Some(Drag::Press(b)),
                Spot::Scrollbar => self.drag = Some(Drag::Scroll { y }),
                Spot::Blank => {}
            },
            Some(Target::Fret(..)) => {
                self.drag = Some(Drag::Strum { at: None, note: None });
                self.strum_to(target);
            }
            // A strum starts beside the strings as often as on one.
            None if (guitar::Y..guitar::Y + guitar::H).contains(&y) => {
                self.drag = Some(Drag::Strum { at: None, note: None });
            }
            None => {}
        }
    }

    pub fn mouse_move(&mut self, x: f32, y: f32, fine: bool) {
        match &mut self.drag {
            Some(Drag::Knob { id, y: from, value }) => {
                let travel = if fine { 900.0 } else { 190.0 };
                *value = (*value + (*from - y) / travel).clamp(0.0, 1.0);
                *from = y;
                let (id, value) = (*id, *value);
                self.edits.set(id, value);
            }
            Some(Drag::Scroll { y: from }) => {
                let by = y - *from;
                *from = y;
                self.picker.drag(by);
                self.moved = true;
            }
            Some(Drag::Press(_)) => {
                self.hover = self.target(x, y);
                self.moved = true;
            }
            Some(Drag::Strum { .. }) => {
                let target = self.target(x, y);
                self.strum_to(target);
            }
            None => {
                let target = self.target(x, y);
                if target != self.hover {
                    // Fret markers and the picker are drawn on every frame, the rest with the panels.
                    let quiet = |t: Option<Target>| matches!(t, None | Some(Target::Fret(..) | Target::Picker(_)));
                    self.stale |= !(quiet(target) && quiet(self.hover));
                    self.moved = true;
                    self.hover = target;
                }
            }
        }
    }

    pub fn mouse_up(&mut self) {
        match self.drag.take() {
            Some(Drag::Knob { id, .. }) => self.edits.end(id),
            Some(Drag::Strum { note: Some(note), .. }) => self.edits.shared.from_window.push(Note::Off { note }),
            Some(Drag::Press(b)) if self.hover == Some(Target::Picker(Spot::Button(b))) => self.request = Some(b),
            _ => {}
        }
        self.stale = true;
    }

    pub fn mouse_leave(&mut self) {
        if self.drag.is_none() && self.hover.is_some() {
            self.hover = None;
            self.stale = true;
        }
    }

    pub fn double_click(&mut self, x: f32, y: f32) {
        match self.target(x, y) {
            Some(Target::Knob(id)) => {
                self.edits.once(id, PARAMS[id].default_normalized());
                self.stale = true;
            }
            // Fast clicking on anything else is just clicking.
            _ => self.mouse_down(x, y),
        }
    }

    /// `notches` of the wheel, positive away from the user. Returns whether it did anything.
    pub fn wheel(&mut self, x: f32, y: f32, notches: f32, fine: bool) -> bool {
        if self.menu {
            if self.drag.is_none() {
                self.picker.wheel(notches);
                self.moved = true;
                self.hover = self.target(x, y);
            }
            return true;
        }
        if self.drag.is_some() {
            return false;
        }
        let Some((p, _)) = cells().find(|(_, c)| inside(*c, x, y)) else { return false };
        match options(p) {
            Some(_) => self.nudge(p as usize, -notches),
            None => {
                let step = if fine { 0.005 } else { 0.03 };
                self.edits.once(p as usize, (self.value(p as usize) + notches * step).clamp(0.0, 1.0));
            }
        }
        true
    }

    fn nudge(&mut self, id: usize, by: f32) {
        let p = &PARAMS[id];
        let next = (p.plain(self.value(id)) + by.signum()).clamp(0.0, p.steps() as f32);
        self.edits.once(id, p.normalized(next));
    }

    /// Loads a preset, as clicking its sleeve does.
    pub fn load(&mut self, id: Id) {
        let Some(preset) = self.picker.get(id) else { return };
        for (i, v) in preset.values() {
            if let Some(v) = v.filter(|v| (v - self.value(i)).abs() > 1e-6) {
                self.edits.once(i, v);
            }
        }
        self.preset = Some(id);
        self.picker.redraw();
    }

    // ---- the player's own presets ----

    pub fn menu_open(&self) -> bool {
        self.menu
    }

    fn open_menu(&mut self) {
        self.update(Picker::refresh);
        self.menu = true;
    }

    /// Does something that may move the presets to other places, and finds the loaded one again.
    fn update<T>(&mut self, change: impl FnOnce(&mut Picker) -> T) -> T {
        let old = self.preset.and_then(|id| Some((self.picker.pack(id.pack).name.clone(), self.picker.get(id)?.name.clone())));
        let result = change(&mut self.picker);
        self.preset = old.and_then(|(pack, name)| self.picker.named(&pack, &name));
        self.picker.redraw();
        self.stale = true;
        result
    }

    /// The button that was clicked. What it needs, such as a file dialog, is up to the caller.
    pub fn take_request(&mut self) -> Option<Button> {
        self.request.take()
    }

    pub fn has_request(&self) -> bool {
        self.request.is_some()
    }

    /// Where the dialogs start.
    pub fn folder(&self) -> Option<&Path> {
        self.picker.folder()
    }

    /// What a dialog for `button` proposes as the name.
    pub fn proposal(&self, button: Button) -> String {
        match button {
            Button::Share(i) => self.picker.pack(i).name.clone(),
            _ => self.preset.and_then(|id| self.picker.get(id)).map_or("My sound".to_string(), |p| p.name.clone()),
        }
    }

    /// The file that Save or Share writes, called `name`.
    pub fn file(&self, button: Button, name: &str) -> Option<String> {
        match button {
            Button::Share(i) => self.picker.shared(i, name),
            _ => {
                let mut preset = presets::capture(name, &self.edits.shared.values);
                if preset.name.is_empty() {
                    preset.name = "My sound".to_string();
                }
                Some(ghostnote_presets::write(&ghostnote_presets::File::Preset(preset), PLUGIN))
            }
        }
    }

    /// Writes the current sound or a pack to `path`; the file's name becomes its name.
    pub fn save(&mut self, button: Button, path: &Path) {
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        let Some(text) = self.file(button, &name) else { return };
        let saved = self.update(|p| p.save(path, &text));
        if button == Button::Save && saved.is_some() {
            self.preset = saved;
        }
    }

    /// Adds a preset or pack and shows it. `None` for a file that is no text.
    pub fn install(&mut self, text: Option<&str>) {
        self.update(|p| match text {
            Some(text) => p.install(text),
            None => p.unreadable(),
        });
        self.menu = true;
        self.hover = None;
    }

    fn loaded(&self) -> Option<&Preset> {
        self.picker.get(self.preset?)
    }

    /// Moves a pick held over the strings: every new string or fret it reaches is played.
    fn strum_to(&mut self, target: Option<Target>) {
        let next = match target {
            Some(Target::Fret(s, f)) => Some((s, f)),
            _ => None,
        };
        let open = self.model().open;
        let Some(Drag::Strum { at, note }) = &mut self.drag else { return };
        if next.is_none() || next == *at {
            return;
        }
        *at = next;
        let queue = &self.edits.shared.from_window;
        if let Some(n) = note.take() {
            queue.push(Note::Off { note: n });
        }
        if let Some((s, f)) = next {
            let n = open[s] + f as u8;
            queue.push(Note::On { note: n, velocity: 0.8 });
            *note = Some(n);
        }
        self.hover = target;
    }

    /// Advances animations and reports what has to be redrawn. Call it about 60 times a second.
    pub fn tick(&mut self) -> Changed {
        let mut all = self.stale | self.picker.tick();
        let shared = &self.edits.shared;
        for (i, seen) in self.seen.iter_mut().enumerate() {
            let v = shared.values.get(i);
            // The host may move parameters too (automation, a loaded project).
            if v != *seen {
                *seen = v;
                all = true;
            }
        }
        if all && self.preset.is_none() {
            self.preset = self.picker.matching(&shared.values);
            self.picker.redraw();
        }
        let strings = shared.strings();
        let meter = [shared.meter[0].get(), shared.meter[1].get()];
        let lively = |v: &[StringView; 6]| v.iter().any(|s| s.level > 1e-4 || s.fret.is_some());
        let moving = lively(&strings) || lively(&self.strings);
        let level = meter.iter().zip(&self.meter).any(|(a, b)| (a - b).abs() > 1e-4);
        let hover = matches!(self.hover, Some(Target::Fret(..)));
        self.strings = strings;
        self.meter = meter;
        self.phase = (self.phase + 0.9) % 1000.0;
        self.stale = all;
        if all | std::mem::take(&mut self.moved) {
            Changed::All
        } else if moving || level || hover {
            Changed::Motion
        } else {
            Changed::Nothing
        }
    }

    /// Draws the window at `scale` and returns it.
    pub fn render(&mut self, scale: f32) -> Option<&Pixmap> {
        let (w, h) = ((WIDTH * scale).round() as u32, (HEIGHT * scale).round() as u32);
        let model = self.guitar();
        if self.still.as_ref().is_none_or(|p| (p.width(), p.height()) != (w, h)) {
            self.still = Some(Pixmap::new(w, h)?);
            self.frame = Some(Pixmap::new(w, h)?);
            self.stale = true;
        }
        if self.wood.as_ref().is_none_or(|(m, s, _)| (*m, *s) != (model, scale)) {
            let mut pm = Pixmap::new(w, h)?;
            pm.fill(theme::BG.color());
            let mut c = Canvas { pm: &mut pm, scale, fonts: &self.fonts };
            guitar::draw(&mut c, model);
            for p in &PANELS {
                hardware::plate(&mut c, p.x, p.y, p.w, ROW);
                c.text(p.x + 20.0, p.y + 13.0, 10.5, true, Align::Left, theme::TEXT, p.title);
            }
            self.wood = Some((model, scale, pm));
            self.stale = true;
        }
        if self.knobs.as_ref().is_none_or(|k| k.scale != scale) {
            self.knobs = Some(Knobs::new(scale, &self.fonts)?);
            self.stale = true;
        }
        if let Some(name) = self.loaded().map(|p| &p.name).filter(|n| self.small.as_ref().is_none_or(|(k, s, _)| (k, *s) != (n, scale))) {
            self.small = covers::sleeve(name, SMALL, scale, &self.fonts).map(|pm| (name.clone(), scale, pm));
        }
        if self.stale {
            let mut still = self.still.take()?;
            // Copied, not blended: this runs for every step of a knob.
            still.data_mut().copy_from_slice(self.wood.as_ref()?.2.data());
            self.panels(&mut Canvas { pm: &mut still, scale, fonts: &self.fonts });
            self.still = Some(still);
            self.stale = false;
            self.backdrop = None;
        }
        if !self.menu {
            self.backdrop = None;
        } else if self.backdrop.is_none() {
            let mut behind = self.still.clone()?;
            let mut c = Canvas { pm: &mut behind, scale, fonts: &self.fonts };
            guitar::draw_strings(&mut c, &self.model(), &self.strings, self.phase, None);
            // Everything but the header, which stays usable.
            let top = picker::BOX[1] - 2.0;
            c.rect(0.0, top, WIDTH, HEIGHT - top, Ink(0, 0, 0, 0.5));
            self.backdrop = Some(behind);
        }
        let mut frame = self.frame.take()?;
        frame.data_mut().copy_from_slice(self.backdrop.as_ref().or(self.still.as_ref())?.data());
        let mut c = Canvas { pm: &mut frame, scale, fonts: &self.fonts };
        if self.menu {
            let hover = match self.hover {
                Some(Target::Picker(spot)) => Some(spot),
                _ => None,
            };
            self.picker.draw(&mut c, self.preset, hover, matches!(self.drag, Some(Drag::Scroll { .. })))?;
        } else {
            let hover = match self.hover {
                Some(Target::Fret(s, f)) => Some((s, f)),
                _ => None,
            };
            guitar::draw_strings(&mut c, &self.model(), &self.strings, self.phase, hover);
        }
        self.draw_meter(&mut c);
        self.frame = Some(frame);
        self.frame.as_ref()
    }

    fn panels(&self, c: &mut Canvas) {
        self.header(c);
        self.tabs(c);
        for (p, cell) in cells() {
            let id = p as usize;
            match options(p) {
                None => self.knob(c, p, cell),
                Some(names) if names.len() > 4 => self.stepper(c, p, cell),
                Some(names) => {
                    let live = self.live(p);
                    let now = PARAMS[id].plain(self.value(id)) as usize;
                    let mid = cell[0] + cell[2] * 0.5;
                    if names.len() < 4 {
                        let ink = if live { theme::TEXT } else { theme::TEXT_DIM };
                        c.text(mid, cell[1] + 82.0, 11.0, false, Align::Center, ink, PARAMS[id].label);
                    } else if p != P::Amp {
                        // The amp's own list needs no title besides the panel's.
                        c.text(mid, cell[1] + 13.0, 10.5, true, Align::Center, theme::TEXT_SUB, PARAMS[id].label);
                    }
                    let row = |i: usize| option_box(cell, names.len(), i);
                    let middle = |i: usize| row(i)[1] + row(i)[3] * 0.5;
                    // The switch and its longest name are centred together.
                    let widest = names.iter().map(|n| n.len()).max().unwrap_or(0) as f32 * 6.0;
                    let x = mid - (14.0 + widest) * 0.5;
                    let hot = matches!(self.hover, Some(Target::Option(h, _)) if h == id);
                    let last = names.len() - 1;
                    hardware::switch(c, x, middle(0) - 7.0, middle(last) + 7.0, middle(now.min(last)), live, hot);
                    for (i, name) in names.iter().enumerate() {
                        let hot = self.hover == Some(Target::Option(id, i));
                        let ink = if i == now && live { theme::TEXT_HI } else if hot { theme::TEXT } else { theme::TEXT_DIM.mix(theme::TEXT_SUB, 0.4) };
                        c.text(x + 13.0, middle(i), 11.0, i == now, Align::Left, ink, name);
                    }
                }
            }
        }
    }

    fn header(&self, c: &mut Canvas) {
        let w = c.text(16.0, 24.0, 15.0, true, Align::Left, theme::TEXT_HI, "Guitar");
        let x = 16.0 + w + 12.0;
        let w = hardware::ghost(c, x, 24.0, 14.0, theme::TEXT_HI);
        c.text(x + w + 6.0, 24.5, 12.5, true, Align::Left, theme::TEXT_HI, "Ghostnote");
        let [x, y, w, h] = PRESET_BOX;
        let hot = matches!(self.hover, Some(Target::PresetMenu));
        hardware::glass(c, x, y, w, h, 5.0);
        if hot || self.menu {
            c.round(x, y, w, h, 5.0, Ink(255, 255, 255, 0.06));
        }
        for (d, cx) in [(-1, x + 14.0), (1, x + w - 14.0)] {
            let ink = if self.hover == Some(Target::PresetStep(d)) { theme::TEXT_HI } else { theme::TEXT_SUB };
            let (cy, s) = (y + h * 0.5, d as f32 * 2.5);
            c.line(cx - s, cy - 4.5, cx + s, cy, 1.6, ink);
            c.line(cx + s, cy, cx - s, cy + 4.5, 1.6, ink);
        }
        let mid = x + w * 0.5;
        match self.loaded() {
            Some(preset) => {
                let edited = !preset.matches(&self.edits.shared.values);
                let name = if edited { format!("{} (edited)", preset.name) } else { preset.name.clone() };
                let name = c.shorten(12.5, true, &name, w - 56.0 - SMALL - 17.0);
                // The sleeve and the name are centred together.
                let left = mid - (SMALL + 9.0 + c.width(12.5, true, &name)) * 0.5;
                if let Some((_, _, pm)) = &self.small {
                    c.copy(pm, left, y + (h - SMALL) * 0.5);
                }
                c.text(left + SMALL + 9.0, y + h * 0.5, 12.5, true, Align::Left, theme::TEXT_HI, &name);
            }
            None => {
                c.text(mid, y + h * 0.5, 12.5, false, Align::Center, theme::TEXT, "Choose a preset");
            }
        }
    }

    fn tabs(&self, c: &mut Canvas) {
        let now = self.guitar();
        for (i, m) in MODELS.iter().enumerate() {
            let [x, y, w, h] = tab_box(i);
            let hot = self.hover == Some(Target::Option(P::Guitar as usize, i));
            if i == now {
                c.round(x + 2.0, y, w - 4.0, h, 7.0, Ink(255, 255, 255, 0.12));
            } else if hot {
                c.round(x + 2.0, y, w - 4.0, h, 7.0, Ink(255, 255, 255, 0.05));
            }
            let ink = if i == now { theme::TEXT_HI } else if hot { theme::TEXT } else { theme::TEXT_SUB };
            c.text(x + w * 0.5, y + h * 0.5, 12.0, i == now, Align::Center, ink, m.name);
        }
    }

    fn busy(&self, id: usize) -> (bool, bool) {
        let dragged = matches!(self.drag, Some(Drag::Knob { id: d, .. }) if d == id);
        (self.hover == Some(Target::Knob(id)) || dragged, dragged)
    }

    fn knob(&self, c: &mut Canvas, p: P, cell: [f32; 4]) {
        let id = p as usize;
        let v = self.value(id);
        let live = self.live(p);
        let (hot, dragged) = self.busy(id);
        let (x, y) = (cell[0] + cell[2] * 0.5, cell[1] + 47.0);
        // The scale of values that can go both ways lights up from the middle.
        let zero = match PARAMS[id].range {
            Range::Linear(lo, hi) if lo < 0.0 => -lo / (hi - lo),
            _ if matches!(p, P::Bass | P::Mid | P::Treble | P::Presence) => 0.5,
            _ => 0.0,
        };
        let state = if dragged { Touch::Held } else if hot { Touch::Hover } else { Touch::None };
        let finish = if AMP.contains(&p) { Finish::Metal } else { Finish::Black };
        if let Some(knobs) = &self.knobs {
            knobs.draw(c, x, y, finish, v, zero, live, state);
        }
        let label = cell[1] + 82.0;
        if hot {
            c.text(x, label, 11.0, true, Align::Center, theme::TEXT_HI, &PARAMS[id].text(v));
        } else {
            let ink = if live { theme::TEXT } else { theme::TEXT_DIM };
            c.text(x, label, 11.0, false, Align::Center, ink, PARAMS[id].label);
        }
    }

    fn stepper(&self, c: &mut Canvas, p: P, cell: [f32; 4]) {
        let id = p as usize;
        let live = self.live(p);
        let x = cell[0] + cell[2] * 0.5;
        hardware::glass(c, x - 27.0, cell[1] + 25.0, 54.0, 21.0, 3.0);
        let ink = if live { theme::TEXT_HI } else { theme::TEXT_DIM };
        c.text(x, cell[1] + 35.5, 12.0, true, Align::Center, ink, &PARAMS[id].text(self.value(id)));
        for d in [-1, 1] {
            hardware::push(c, step_box(cell, d), d, live, self.hover == Some(Target::Step(id, d)));
        }
        let ink = if live { theme::TEXT } else { theme::TEXT_DIM };
        c.text(x, cell[1] + 82.0, 11.0, false, Align::Center, ink, PARAMS[id].label);
    }

    fn draw_meter(&self, c: &mut Canvas) {
        let (x, w) = (WIDTH - 176.0, 160.0);
        for (i, level) in self.meter.iter().enumerate() {
            let y = 18.0 + i as f32 * 7.0;
            let db = 20.0 * level.max(1e-5).log10();
            hardware::lights(c, x, y, w, ((db + 54.0) / 54.0).clamp(0.0, 1.0), db > -1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    fn editor() -> Editor {
        let shared = std::sync::Arc::new(crate::shared::Shared::new());
        Editor::new(Edits { shared, handler: Default::default() }, Fonts::embedded(), None)
    }

    #[test]
    fn a_button_asks_once_and_only_if_released_on_it() {
        let mut e = editor();
        e.mouse_down(520.0, 24.0);
        e.mouse_up();
        assert!(e.menu_open());
        let at = (0..WIDTH as i32).map(|x| (x as f32, picker::BOX[1] + 20.0));
        let (x, y) = at.into_iter().find(|(x, y)| e.target(*x, *y) == Some(Target::Picker(Spot::Button(Button::Save)))).expect("a button");
        e.mouse_down(x, y);
        e.mouse_move(x, y + 100.0, false);
        e.mouse_up();
        assert_eq!(e.take_request(), None);
        e.mouse_down(x, y);
        e.mouse_up();
        assert_eq!((e.take_request(), e.take_request()), (Some(Button::Save), None));
    }

    #[test]
    fn the_mouse_and_the_wheel_redraw_the_picker() {
        let mut e = editor();
        e.mouse_down(520.0, 24.0);
        e.mouse_up();
        for i in 0..20 {
            e.install(Some(&e.file(Button::Save, &format!("Sound {i}")).expect("a file")));
        }
        let settle = |e: &mut Editor| {
            e.tick();
            e.render(1.0);
            assert_eq!(e.tick(), Changed::Nothing);
        };
        settle(&mut e);
        e.wheel(500.0, 300.0, 2.0, false);
        assert_eq!(e.tick(), Changed::All);
        settle(&mut e);
        e.mouse_move(90.0, 200.0, false);
        assert_eq!(e.tick(), Changed::All);
    }

    #[test]
    fn a_saved_sound_can_be_loaded_again() {
        let mut e = editor();
        e.edits.once(P::Tone as usize, 0.123);
        let text = e.file(Button::Save, "Mine").expect("a file");
        e.install(Some(&text));
        let id = Id { pack: 1, nth: 0 };
        e.edits.once(P::Tone as usize, 0.9);
        e.load(id);
        assert!((e.value(P::Tone as usize) - 0.123).abs() < 1e-4);
        assert_eq!(e.loaded().map(|p| p.name.as_str()), Some("Mine"));
        // Installing something that sorts before it doesn't change what is loaded.
        e.install(Some(&e.file(Button::Save, "Another").expect("a file")));
        assert_eq!(e.loaded().map(|p| p.name.as_str()), Some("Mine"));
        e.install(None);
        e.install(Some("{}"));
        assert!(e.render(1.0).is_some());
    }
}
