//! The plugin's window: header, controls, preset picker and mouse handling, independent of the
//! platform. `window` puts it on screen. What is special about a plugin is its [`Face`].

pub mod covers;
#[cfg(windows)]
mod dialogs;
pub mod hardware;
pub mod paint;
pub mod picker;
#[cfg(windows)]
pub mod window;

use std::path::Path;

use tiny_skia::Pixmap;

use crate::About;
use crate::edits::Edits;
use crate::params::{Param, Range, Values};
use crate::presets::Preset;
use hardware::{Finish, Knobs, Touch};
use paint::*;
use picker::{Button, Id, Picker, Spot};

/// Window size in unscaled units.
pub const WIDTH: f32 = 1040.0;
pub const HEIGHT: f32 = 634.0;
/// Where the header ends and the plugin's own part begins.
pub const TOP: f32 = 46.0;

/// Knobs turn from 7 o'clock to 5 o'clock.
const A0: f32 = std::f32::consts::PI * 0.75;
const SWEEP: f32 = std::f32::consts::PI * 1.5;
const PRESET_BOX: [f32; 4] = [WIDTH * 0.5 - 130.0, 10.0, 260.0, 28.0];
/// Side of the sleeve in the preset box.
const SMALL: f32 = 22.0;
/// Height of a line in a drop-down list, and how many fit below each other.
const LINE: f32 = 19.0;
const LINES: usize = 14;

/// What a plugin's window has below the header.
pub trait Face {
    /// What is behind the controls, drawn again only when [`page`](Self::page) changes.
    fn back(&self, c: &mut Canvas, page: usize);

    /// Which picture [`back`](Self::back) and which controls belong to the current values and tab.
    fn page(&self, values: &Values) -> usize;

    fn controls(&self, page: usize) -> Vec<Control>;

    /// Whether a control does anything with the current values.
    fn live(&self, id: usize, values: &Values) -> bool;

    /// Drawn over the controls, whenever a value changes.
    fn front(&self, _c: &mut Canvas, _scene: &Scene) {}

    /// Drawn on every frame.
    fn motion(&mut self, _c: &mut Canvas, _scene: &Scene) {}

    /// Whether [`motion`](Self::motion) has something to show, after the sound has changed.
    fn lively(&self, view: &[f32]) -> bool;

    /// Whether the window is of the modern kind: dark glass and light instead of metal and levers.
    fn flat(&self) -> bool {
        false
    }

    /// The parts of the window that [`motion`](Self::motion) draws in.
    fn motion_boxes(&self) -> Vec<[f32; 4]>;

    /// The part of the face at a point that isn't a [`Control`].
    fn hit(&self, _x: f32, _y: f32, _scene: &Scene) -> Option<Own> {
        None
    }

    /// Whether only [`motion`](Self::motion) shows that the mouse is on it.
    fn quiet(&self, _own: Own) -> bool {
        true
    }

    /// The mouse was pressed outside the controls. Returns whether to follow it until it's released.
    fn press(&mut self, _at: Option<Own>, _x: f32, _y: f32, _edits: &Edits) -> bool {
        false
    }

    /// The mouse was moved since [`press`](Self::press).
    fn drag(&mut self, _at: Option<Own>, _x: f32, _y: f32, _edits: &Edits) {}

    fn release(&mut self, _edits: &Edits) {}

    /// Returns whether it did anything.
    fn wheel(&mut self, _at: Own, _notches: f32, _edits: &Edits) -> bool {
        false
    }
}

/// A part of a [`Face`], with a meaning only the face knows.
pub type Own = (u32, i32);

/// What a face is drawn from.
pub struct Scene<'a> {
    pub values: &'a Values,
    /// What [`Engine::view`](crate::Engine::view) wrote.
    pub view: &'a [f32],
    /// Counts up while the window is open.
    pub phase: f32,
    pub hover: Option<Own>,
}

/// A parameter in the window.
pub struct Control {
    pub id: usize,
    /// Knobs have their middle 47 below its top and their label 82 below it.
    pub area: [f32; 4],
    pub kind: Kind,
}

#[derive(Clone, Copy)]
pub enum Kind {
    Knob(Finish),
    /// A slide switch beside the names of its choices.
    Switch { titled: bool },
    /// A small display with arrows below it.
    Step,
    /// A display with arrows beside it that opens a list. Fills its area.
    List,
    /// The same in the place of a knob, with a label.
    Pick,
}

/// Something the mouse can be over.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Target {
    Knob(usize),
    /// One option of a choice.
    Option(usize, usize),
    /// Steps a long choice by one.
    Step(usize, i32),
    /// Opens the list of a long choice.
    List(usize),
    PresetMenu,
    PresetStep(i32),
    /// Something in the open preset picker.
    Picker(Spot),
    /// Anywhere outside the open preset picker or list.
    Backdrop,
    /// Something only the face knows.
    Own(Own),
}

/// What a press started, until the button is released.
enum Drag {
    Knob { id: usize, y: f32, value: f32 },
    Scroll { y: f32 },
    /// Buttons act when the mouse is released on them.
    Press(Button),
    Own,
}

pub struct Editor {
    about: &'static About,
    edits: Edits,
    fonts: Fonts,
    face: Box<dyn Face>,
    page: usize,
    controls: Vec<Control>,
    /// The open list: its parameter and where it is.
    list: Option<(usize, [f32; 4])>,
    preset: Option<Id>,
    menu: bool,
    picker: Picker,
    request: Option<Button>,
    hover: Option<Target>,
    drag: Option<Drag>,
    phase: f32,
    /// Layers, redrawn only when what they show changes.
    ground: Option<(usize, f32, Pixmap)>,
    knobs: Option<Knobs>,
    /// The small sleeve in the header.
    small: Option<(String, f32, Pixmap)>,
    /// The darkened window behind the open picker.
    backdrop: Option<Pixmap>,
    still: Option<Pixmap>,
    frame: Option<Pixmap>,
    seen: Vec<f32>,
    view: Vec<f32>,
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
    /// Only what the face draws on every frame, and the meter.
    Motion,
    All,
}

pub fn inside(b: [f32; 4], x: f32, y: f32) -> bool {
    x >= b[0] && x < b[0] + b[2] && y >= b[1] && y < b[1] + b[3]
}

fn options(p: &Param) -> Option<&'static [&'static str]> {
    match p.range {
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

/// Columns and rows of a list.
fn grid(count: usize) -> (usize, usize) {
    let columns = count.div_ceil(LINES);
    (columns, count.div_ceil(columns))
}

/// Where a list opens: below its control, or above it where there is more room.
fn list_box(names: &[&str], from: [f32; 4]) -> [f32; 4] {
    let (columns, rows) = grid(names.len());
    let widest = names.iter().map(|n| n.len()).max().unwrap_or(0) as f32;
    let w = (widest * 6.4 + 26.0).max(from[2] / columns as f32) * columns as f32 + 8.0;
    let h = rows as f32 * LINE + 8.0;
    let x = (from[0] + from[2] * 0.5 - w * 0.5).clamp(6.0, WIDTH - w - 6.0);
    let below = from[1] + from[3] + 3.0;
    let y = if below + h < HEIGHT - 4.0 { below } else { (from[1] - h - 3.0).max(4.0) };
    [x, y, w, h]
}

fn line_box(b: [f32; 4], count: usize, i: usize) -> [f32; 4] {
    let (columns, rows) = grid(count);
    let w = (b[2] - 8.0) / columns as f32;
    [b[0] + 4.0 + w * (i / rows) as f32, b[1] + 4.0 + LINE * (i % rows) as f32, w, LINE]
}

/// The display of a [`Kind::Pick`].
fn pick_box(cell: [f32; 4]) -> [f32; 4] {
    let w = (cell[2] - 8.0).min(92.0);
    [cell[0] + (cell[2] - w) * 0.5, cell[1] + 36.0, w, 22.0]
}

/// The middle part of a [`Kind::List`], which opens it. The rest are its arrows.
const ARROW: f32 = 15.0;

impl Editor {
    /// `folder` holds the player's presets. Without one they are forgotten with the window.
    pub fn new(about: &'static About, edits: Edits, fonts: Fonts, folder: Option<&Path>) -> Self {
        let picker = Picker::new(about, folder);
        let preset = picker.matching(&edits.shared.values);
        let face = (about.face)();
        let page = face.page(&edits.shared.values);
        Self {
            about,
            fonts,
            page,
            controls: face.controls(page),
            face,
            list: None,
            preset,
            menu: false,
            picker,
            request: None,
            hover: None,
            drag: None,
            phase: 0.0,
            ground: None,
            knobs: None,
            small: None,
            backdrop: None,
            still: None,
            frame: None,
            seen: vec![f32::NAN; about.params.len()],
            view: vec![0.0; about.view],
            meter: [0.0; 2],
            stale: true,
            moved: false,
            edits,
        }
    }

    fn value(&self, id: usize) -> f32 {
        self.edits.shared.values.get(id)
    }

    fn param(&self, id: usize) -> &'static Param {
        &self.about.params[id]
    }

    fn scene(&self) -> Scene<'_> {
        let hover = match self.hover {
            Some(Target::Own(own)) => Some(own),
            _ => None,
        };
        Scene { values: &self.edits.shared.values, view: &self.view, phase: self.phase, hover }
    }

    /// Everything in the window that shows a parameter as a control, by its id.
    pub fn controls(&self) -> &[Control] {
        &self.controls
    }

    pub fn target(&self, x: f32, y: f32) -> Option<Target> {
        if self.menu {
            return Some(self.picker.hit(x, y).map_or(Target::Backdrop, Target::Picker));
        }
        if let Some((id, b)) = self.list {
            let count = options(self.param(id)).map_or(0, |n| n.len());
            return Some((0..count).find(|&i| inside(line_box(b, count, i), x, y)).map_or(Target::Backdrop, |i| Target::Option(id, i)));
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
        self.control(x, y).or_else(|| self.face.hit(x, y, &self.scene()).map(Target::Own))
    }

    fn control(&self, x: f32, y: f32) -> Option<Target> {
        self.controls.iter().filter_map(|c| {
            let id = c.id;
            let cell = if matches!(c.kind, Kind::Pick) { pick_box(c.area) } else { c.area };
            if !inside(cell, x, y) {
                return None;
            }
            let count = options(self.param(id)).map_or(0, |n| n.len());
            match c.kind {
                Kind::Knob(_) => (y > cell[1] + 18.0).then_some(Target::Knob(id)),
                Kind::Step => [-1, 1].into_iter().find(|&d| inside(step_box(cell, d), x, y)).map(|d| Target::Step(id, d)),
                Kind::Switch { .. } => (0..count).find(|&i| inside(option_box(cell, count, i), x, y)).map(|i| Target::Option(id, i)),
                Kind::List | Kind::Pick if x < cell[0] + ARROW => Some(Target::Step(id, -1)),
                Kind::List | Kind::Pick if x > cell[0] + cell[2] - ARROW => Some(Target::Step(id, 1)),
                Kind::List | Kind::Pick => Some(Target::List(id)),
            }
        })
        .next()
    }

    pub fn mouse_down(&mut self, x: f32, y: f32) {
        self.stale = true;
        let target = self.target(x, y);
        self.hover = target;
        if self.list.take().is_some() && target == Some(Target::Backdrop) {
            return;
        }
        match target {
            Some(Target::Knob(id)) => {
                self.edits.begin(id);
                self.drag = Some(Drag::Knob { id, y, value: self.value(id) });
            }
            Some(Target::Option(id, i)) => self.edits.once(id, self.param(id).normalized(i as f32)),
            Some(Target::Step(id, d)) => self.nudge(id, d as f32),
            Some(Target::List(id)) => {
                let from = self.controls.iter().find(|c| c.id == id).map(|c| if matches!(c.kind, Kind::Pick) { pick_box(c.area) } else { c.area });
                if let (Some(from), Some(names)) = (from, options(self.param(id))) {
                    self.list = Some((id, list_box(names, from)));
                }
            }
            Some(Target::PresetMenu) => self.open_menu(),
            Some(Target::Backdrop) => self.menu = false,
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
                Spot::Shelf(i) => self.picker.show(i),
                Spot::Blank => {}
            },
            Some(Target::Own(own)) => self.press(Some(own), x, y),
            None => self.press(None, x, y),
        }
    }

    fn press(&mut self, own: Option<Own>, x: f32, y: f32) {
        if self.face.press(own, x, y, &self.edits) {
            self.drag = Some(Drag::Own);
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
            Some(Drag::Own) => {
                let own = self.face.hit(x, y, &self.scene());
                self.face.drag(own, x, y, &self.edits);
                if own.is_some() {
                    self.hover = own.map(Target::Own);
                }
                self.moved = true;
            }
            None => {
                let target = self.target(x, y);
                if target != self.hover {
                    // These are drawn on every frame, the rest with the panels.
                    let quiet = |t: Option<Target>| match t {
                        None | Some(Target::Picker(_)) => true,
                        Some(Target::Own(own)) => self.face.quiet(own),
                        _ => self.list.is_some(),
                    };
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
            Some(Drag::Own) => self.face.release(&self.edits),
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
                self.edits.once(id, self.param(id).default_normalized());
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
        if let Some((id, _)) = self.list {
            self.nudge(id, -notches);
            return true;
        }
        let Some(id) = self.controls.iter().find(|c| inside(c.area, x, y)).map(|c| c.id) else {
            let own = self.face.hit(x, y, &self.scene());
            return own.is_some_and(|own| self.face.wheel(own, notches, &self.edits));
        };
        match self.param(id).range {
            Range::Choice(_) => self.nudge(id, -notches),
            Range::Whole(..) => self.nudge(id, notches),
            _ => {
                let step = if fine { 0.005 } else { 0.03 };
                self.edits.once(id, (self.value(id) + notches * step).clamp(0.0, 1.0));
            }
        }
        true
    }

    fn nudge(&mut self, id: usize, by: f32) {
        let p = self.param(id);
        let step = 1.0 / p.steps().max(1) as f32;
        let now = p.normalized(p.plain(self.value(id)));
        self.edits.once(id, (now + by.signum() * step).clamp(0.0, 1.0));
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
                let mut preset = self.about.capture(name, &self.edits.shared.values);
                if preset.name.is_empty() {
                    preset.name = "My sound".to_string();
                }
                Some(ghostnote_presets::write(&ghostnote_presets::File::Preset(preset), self.about.id))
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
        self.list = None;
    }

    fn loaded(&self) -> Option<&Preset> {
        self.picker.get(self.preset?)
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
        let page = self.face.page(&shared.values);
        if page != self.page {
            self.page = page;
            self.controls = self.face.controls(page);
            all = true;
        }
        let meter = [shared.meter[0].get(), shared.meter[1].get()];
        let level = meter.iter().zip(&self.meter).any(|(a, b)| (a - b).abs() > 1e-4);
        let moving = self.face.lively(&self.view);
        shared.shown(&mut self.view);
        let moving = moving || self.face.lively(&self.view);
        let hover = matches!(self.hover, Some(Target::Own(_)));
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

    /// The parts of the window that [`Changed::Motion`] is about.
    pub fn motion_boxes(&self) -> Vec<[f32; 4]> {
        let mut all = self.face.motion_boxes();
        all.push([WIDTH - 180.0, 12.0, 180.0, 22.0]);
        all
    }

    /// Draws the window at `scale` and returns it.
    pub fn render(&mut self, scale: f32) -> Option<&Pixmap> {
        let (w, h) = ((WIDTH * scale).round() as u32, (HEIGHT * scale).round() as u32);
        if self.still.as_ref().is_none_or(|p| (p.width(), p.height()) != (w, h)) {
            self.still = Some(Pixmap::new(w, h)?);
            self.frame = Some(Pixmap::new(w, h)?);
            self.stale = true;
        }
        if self.ground.as_ref().is_none_or(|(p, s, _)| (*p, *s) != (self.page, scale)) {
            let mut pm = Pixmap::new(w, h)?;
            pm.fill(theme::BG.color());
            self.face.back(&mut Canvas { pm: &mut pm, scale, fonts: &self.fonts }, self.page);
            self.ground = Some((self.page, scale, pm));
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
            still.data_mut().copy_from_slice(self.ground.as_ref()?.2.data());
            let mut c = Canvas { pm: &mut still, scale, fonts: &self.fonts };
            self.header(&mut c);
            for control in &self.controls {
                self.draw_control(&mut c, control);
            }
            self.face.front(&mut c, &self.scene());
            self.still = Some(still);
            self.stale = false;
            self.backdrop = None;
        }
        if !self.menu {
            self.backdrop = None;
        } else if self.backdrop.is_none() {
            let mut behind = self.still.clone()?;
            self.moving(&mut behind, scale);
            // Everything but the header, which stays usable.
            let top = picker::BOX[1] - 2.0;
            let mut c = Canvas { pm: &mut behind, scale, fonts: &self.fonts };
            c.rect(0.0, top, WIDTH, HEIGHT - top, Ink(0, 0, 0, 0.5));
            self.backdrop = Some(behind);
        }
        let mut frame = self.frame.take()?;
        frame.data_mut().copy_from_slice(self.backdrop.as_ref().or(self.still.as_ref())?.data());
        if self.menu {
            let hover = match self.hover {
                Some(Target::Picker(spot)) => Some(spot),
                _ => None,
            };
            let mut c = Canvas { pm: &mut frame, scale, fonts: &self.fonts };
            self.picker.draw(&mut c, self.preset, hover, matches!(self.drag, Some(Drag::Scroll { .. })))?;
        } else {
            self.moving(&mut frame, scale);
        }
        let mut c = Canvas { pm: &mut frame, scale, fonts: &self.fonts };
        self.draw_list(&mut c);
        self.draw_meter(&mut c);
        self.frame = Some(frame);
        self.frame.as_ref()
    }

    fn moving(&mut self, pm: &mut Pixmap, scale: f32) {
        let hover = match self.hover {
            Some(Target::Own(own)) if !self.menu => Some(own),
            _ => None,
        };
        let scene = Scene { values: &self.edits.shared.values, view: &self.view, phase: self.phase, hover };
        self.face.motion(&mut Canvas { pm, scale, fonts: &self.fonts }, &scene);
    }

    fn draw_control(&self, c: &mut Canvas, control: &Control) {
        let (id, cell) = (control.id, control.area);
        let live = self.face.live(id, &self.edits.shared.values);
        match control.kind {
            Kind::Knob(finish) => self.knob(c, id, finish, live, cell),
            Kind::Step => self.stepper(c, id, live, cell),
            Kind::Switch { titled } => self.switch(c, id, titled, live, cell),
            Kind::List => self.closed_list(c, id, live, cell),
            Kind::Pick => {
                self.closed_list(c, id, live, pick_box(cell));
                let ink = if live { theme::TEXT } else { theme::TEXT_DIM };
                c.text(cell[0] + cell[2] * 0.5, cell[1] + 82.0, 11.0, false, Align::Center, ink, self.param(id).label);
            }
        }
    }

    fn switch(&self, c: &mut Canvas, id: usize, titled: bool, live: bool, cell: [f32; 4]) {
        let p = self.param(id);
        let names = options(p).unwrap_or_default();
        let now = p.plain(self.value(id)) as usize;
        let mid = cell[0] + cell[2] * 0.5;
        if names.len() < 4 {
            let ink = if live { theme::TEXT } else { theme::TEXT_DIM };
            c.text(mid, cell[1] + 82.0, 11.0, false, Align::Center, ink, p.label);
        } else if titled {
            c.text(mid, cell[1] + 13.0, 10.5, true, Align::Center, theme::TEXT_SUB, p.label);
        }
        let row = |i: usize| option_box(cell, names.len(), i);
        let middle = |i: usize| row(i)[1] + row(i)[3] * 0.5;
        if self.face.flat() {
            let [x, y, w, _] = row(0);
            let bottom = row(names.len() - 1);
            hardware::field(c, x, y - 1.5, w, bottom[1] + bottom[3] - y + 3.0);
            for (i, name) in names.iter().enumerate() {
                let [x, y, w, h] = row(i);
                let hot = self.hover == Some(Target::Option(id, i));
                if i == now || hot {
                    // The chosen one is lit from behind.
                    c.round(x + 1.5, y, w - 3.0, h, 4.5, Ink(255, 255, 255, if i == now && live { 0.2 } else { 0.07 }));
                }
                let ink = if i == now && live { theme::TEXT_HI } else if hot { theme::TEXT } else { theme::TEXT_SUB.mix(theme::TEXT_DIM, 0.4) };
                c.text(x + w * 0.5, y + h * 0.5, 11.0, i == now, Align::Center, ink, name);
            }
            return;
        }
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

    fn closed_list(&self, c: &mut Canvas, id: usize, live: bool, [x, y, w, h]: [f32; 4]) {
        if self.face.flat() {
            hardware::field(c, x, y, w, h);
        } else {
            hardware::glass(c, x, y, w, h, 3.5);
        }
        let open = self.list.is_some_and(|(l, _)| l == id);
        if open || self.hover == Some(Target::List(id)) {
            c.round(x, y, w, h, if self.face.flat() { 6.0 } else { 3.5 }, Ink(255, 255, 255, 0.07));
        }
        let ink = if live { theme::TEXT_HI } else { theme::TEXT_DIM };
        let text = c.shorten(11.0, true, &self.param(id).text(self.value(id)), w - ARROW * 2.0 + 4.0);
        c.text(x + w * 0.5, y + h * 0.5, 11.0, true, Align::Center, ink, &text);
        for (d, ax) in [(-1, x + 8.0), (1, x + w - 8.0)] {
            let ink = if self.hover == Some(Target::Step(id, d)) { theme::TEXT_HI } else { theme::TEXT_DIM };
            let s = d as f32 * 1.6;
            c.line(ax - s, y + h * 0.5 - 3.0, ax + s, y + h * 0.5, 1.3, ink);
            c.line(ax + s, y + h * 0.5, ax - s, y + h * 0.5 + 3.0, 1.3, ink);
        }
    }

    fn draw_list(&self, c: &mut Canvas) {
        let Some((id, b)) = self.list else { return };
        let names = options(self.param(id)).unwrap_or_default();
        let now = self.param(id).plain(self.value(id)) as usize;
        let [x, y, w, h] = b;
        c.round(x - 3.0, y, w + 6.0, h + 6.0, 9.0, Ink(0, 0, 0, 0.35));
        c.round(x, y, w, h, 6.0, theme::RAISED);
        c.outline(x + 0.5, y + 0.5, w - 1.0, h - 1.0, 6.0, 1.0, Ink(255, 255, 255, 0.16));
        for (i, name) in names.iter().enumerate() {
            let [lx, ly, lw, lh] = line_box(b, names.len(), i);
            let hot = self.hover == Some(Target::Option(id, i));
            if hot || i == now {
                c.round(lx, ly, lw, lh, 3.5, Ink(255, 255, 255, if hot { 0.14 } else { 0.07 }));
            }
            let ink = if hot || i == now { theme::TEXT_HI } else { theme::TEXT };
            c.text(lx + 11.0, ly + lh * 0.5, 11.5, i == now, Align::Left, ink, name);
        }
    }

    fn header(&self, c: &mut Canvas) {
        let w = c.text(16.0, 24.0, 15.0, true, Align::Left, theme::TEXT_HI, self.about.short);
        let x = 16.0 + w + 12.0;
        let w = hardware::ghost(c, x, 24.0, 14.0, theme::TEXT_HI);
        c.text(x + w + 6.0, 24.5, 12.5, true, Align::Left, theme::TEXT_HI, "Ghostnote");
        let [x, y, w, h] = PRESET_BOX;
        let hot = matches!(self.hover, Some(Target::PresetMenu));
        if self.face.flat() {
            hardware::field(c, x, y, w, h);
        } else {
            hardware::glass(c, x, y, w, h, 5.0);
        }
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

    fn busy(&self, id: usize) -> (bool, bool) {
        let dragged = matches!(self.drag, Some(Drag::Knob { id: d, .. }) if d == id);
        (self.hover == Some(Target::Knob(id)) || dragged, dragged)
    }

    fn knob(&self, c: &mut Canvas, id: usize, finish: Finish, live: bool, cell: [f32; 4]) {
        let p = self.param(id);
        let v = self.value(id);
        let (hot, dragged) = self.busy(id);
        let (x, y) = (cell[0] + cell[2] * 0.5, cell[1] + 47.0);
        // The scale of values that can go both ways lights up from the middle.
        let zero = match p.range {
            Range::Linear(lo, hi) if lo < 0.0 => -lo / (hi - lo),
            Range::Whole(lo, hi) if lo < 0 => -lo as f32 / (hi - lo) as f32,
            _ if finish == Finish::Centred => 0.5,
            _ => 0.0,
        };
        let state = if dragged { Touch::Held } else if hot { Touch::Hover } else { Touch::None };
        if let Some(knobs) = &self.knobs {
            knobs.draw(c, x, y, finish, v, zero, live, state);
        }
        let label = cell[1] + 82.0;
        if hot {
            c.text(x, label, 11.0, true, Align::Center, theme::TEXT_HI, &p.text(v));
        } else {
            let ink = if live { theme::TEXT } else { theme::TEXT_DIM };
            c.text(x, label, 11.0, false, Align::Center, ink, self.param(id).label);
        }
    }

    fn stepper(&self, c: &mut Canvas, id: usize, live: bool, cell: [f32; 4]) {
        let x = cell[0] + cell[2] * 0.5;
        hardware::glass(c, x - 27.0, cell[1] + 25.0, 54.0, 21.0, 3.0);
        let ink = if live { theme::TEXT_HI } else { theme::TEXT_DIM };
        c.text(x, cell[1] + 35.5, 12.0, true, Align::Center, ink, &self.param(id).text(self.value(id)));
        for d in [-1, 1] {
            hardware::push(c, step_box(cell, d), d, live, self.hover == Some(Target::Step(id, d)));
        }
        let ink = if live { theme::TEXT } else { theme::TEXT_DIM };
        c.text(x, cell[1] + 82.0, 11.0, false, Align::Center, ink, self.param(id).label);
    }

    fn draw_meter(&self, c: &mut Canvas) {
        let (x, w) = (WIDTH - 176.0, 160.0);
        for (i, level) in self.meter.iter().enumerate() {
            let y = 18.0 + i as f32 * 7.0;
            let db = 20.0 * level.max(1e-5).log10();
            let level = ((db + 54.0) / 54.0).clamp(0.0, 1.0);
            if self.face.flat() {
                hardware::bar(c, x, y, w, level, db > -1.0);
            } else {
                hardware::lights(c, x, y, w, level, db > -1.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::ABOUT;

    const TONE: usize = 0;

    #[test]
    fn a_list_opens_picks_and_closes() {
        let mut e = editor();
        for (y, value) in [(None, 0.0), (Some(1), 0.5), (Some(2), 1.0)] {
            e.mouse_down(260.0, 111.0);
            e.mouse_up();
            let (id, b) = e.list.expect("an open list");
            match y {
                Some(i) => {
                    let [x, y, ..] = line_box(b, 3, i);
                    e.mouse_down(x + 5.0, y + 5.0);
                }
                None => e.mouse_down(900.0, 600.0),
            }
            e.mouse_up();
            assert!(e.list.is_none());
            assert_eq!(e.value(id), value);
        }
        e.mouse_down(205.0, 111.0);
        assert_eq!(e.value(1), 0.5);
    }

    fn editor() -> Editor {
        let shared = std::sync::Arc::new(crate::shared::Shared::new(ABOUT.params, ABOUT.view));
        Editor::new(&ABOUT, Edits { shared, handler: Default::default() }, Fonts::embedded(), None)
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
        e.edits.once(TONE, 0.123);
        let text = e.file(Button::Save, "Mine").expect("a file");
        e.install(Some(&text));
        let id = Id { pack: 1, nth: 0 };
        e.edits.once(TONE, 0.9);
        e.load(id);
        assert!((e.value(TONE) - 0.123).abs() < 1e-4);
        assert_eq!(e.loaded().map(|p| p.name.as_str()), Some("Mine"));
        // Installing something that sorts before it doesn't change what is loaded.
        e.install(Some(&e.file(Button::Save, "Another").expect("a file")));
        assert_eq!(e.loaded().map(|p| p.name.as_str()), Some("Mine"));
        e.install(None);
        e.install(Some("{}"));
        assert!(e.render(1.0).is_some());
    }
}
