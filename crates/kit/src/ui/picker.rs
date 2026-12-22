//! The preset picker: every pack with its sleeves, and the buttons to save and install presets.
//!
//! A bar on top names the pack in view and holds the buttons; the packs scroll below it.

use std::collections::HashMap;
use std::path::Path;

use ghostnote_presets::library::{InstallError, Kind, Library, Place};
use ghostnote_presets::{File, Pack, clean};
use tiny_skia::Pixmap;

use super::covers::{self, SIZE};
use super::paint::*;
use super::{HEIGHT, WIDTH, hardware, inside};
use crate::About;
use crate::params::Values;
use crate::presets::Preset;

pub const BOX: [f32; 4] = [12.0, 46.0, WIDTH - 24.0, HEIGHT - 60.0];
/// Height of the bar, and of the title of a pack.
const TITLE: f32 = 40.0;
const VIEW: f32 = BOX[3] - TITLE;
const PER_ROW: usize = 7;
const LEFT: f32 = 24.0;
const STEP: f32 = (BOX[2] - 26.0) / PER_ROW as f32;
/// Height of a row whose presets have a category above them, and of one that hasn't.
const SHELF: f32 = 152.0;
const ROW: f32 = 134.0;
/// How long a message stays, in ticks.
const MESSAGE: u32 = 360;

/// A preset by its pack and its place in it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Id {
    pub pack: usize,
    pub nth: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Button {
    Save,
    Install,
    Folder,
    /// Writes a pack into one file to pass on.
    Share(usize),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Spot {
    Preset(Id),
    Button(Button),
    Scrollbar,
    /// The name of a shelf in the bar.
    Shelf(usize),
    /// Nothing to click, but still the picker.
    Blank,
}

/// Where presets of the built-in pack go: those in `groups` one after the other from `column` on.
#[derive(Clone, Debug)]
pub struct Shelf {
    pub title: &'static str,
    pub groups: &'static [&'static str],
    pub row: usize,
    pub column: usize,
}

pub struct Picker {
    about: &'static About,
    /// Title, row and column of the shelves of the built-in pack, and which one each preset is on.
    shelves: Vec<(String, usize, usize)>,
    /// Row and column of each built-in preset.
    places: Vec<(usize, usize)>,
    library: Library,
    sounds: Vec<Vec<Preset>>,
    scroll: f32,
    message: Option<(String, bool, u32)>,
    sleeves: HashMap<String, Pixmap>,
    scale: f32,
    /// What is below the bar, without what the mouse changes.
    view: Option<Pixmap>,
}

impl Picker {
    pub fn new(about: &'static About, folder: Option<&Path>) -> Self {
        let library = Library::new(about.id, about.pack(), folder.map(Path::to_path_buf));
        let (shelves, places) = arrange(about);
        let mut p = Self {
            about,
            shelves,
            places,
            library,
            sounds: Vec::new(),
            scroll: 0.0,
            message: None,
            sleeves: HashMap::new(),
            scale: 0.0,
            view: None,
        };
        p.reload();
        p
    }

    fn reload(&mut self) {
        self.sounds = self.library.shelves().iter().map(|s| s.pack.presets.iter().map(|p| Preset::new(self.about, p)).collect()).collect();
        self.scroll_to(self.scroll);
    }

    /// Looks for files that were added or removed outside the plugin.
    pub fn refresh(&mut self) {
        self.library.refresh();
        self.reload();
    }

    pub fn get(&self, id: Id) -> Option<&Preset> {
        self.sounds.get(id.pack)?.get(id.nth)
    }

    fn ids(&self) -> impl DoubleEndedIterator<Item = Id> + '_ {
        self.sounds.iter().enumerate().flat_map(|(pack, s)| (0..s.len()).map(move |nth| Id { pack, nth }))
    }

    pub fn matching(&self, values: &Values) -> Option<Id> {
        self.ids().find(|id| self.get(*id).is_some_and(|p| p.matches(values)))
    }

    /// The same preset after the packs have changed.
    pub fn named(&self, pack: &str, name: &str) -> Option<Id> {
        self.ids().find(|id| self.pack(id.pack).name == pack && self.get(*id).is_some_and(|p| p.name == name))
    }

    pub fn pack(&self, i: usize) -> &Pack {
        &self.library.shelves()[i].pack
    }

    /// The preset before (-1) or after (1) `from`, all packs in a circle.
    pub fn step(&self, from: Option<Id>, by: i32) -> Option<Id> {
        let all: Vec<_> = self.ids().collect();
        let n = all.len() as i32;
        let at = from.and_then(|id| all.iter().position(|i| *i == id));
        let next = at.map_or(if by > 0 { 0 } else { n - 1 }, |i| (i as i32 + by).rem_euclid(n.max(1)));
        all.get(next as usize).copied()
    }

    // ---- saving and installing ----

    pub fn folder(&self) -> Option<&Path> {
        self.library.folder()
    }

    pub fn install(&mut self, text: &str) {
        match self.library.install(text) {
            Ok(place) => self.arrived(place, if place.known { "Already installed:" } else { "Installed" }),
            Err(e) => self.say(&e.to_string(), false),
        }
    }

    /// For files that couldn't even be read.
    pub fn unreadable(&mut self) {
        self.say(&InstallError::File(ghostnote_presets::Error::NotAPreset).to_string(), false);
    }

    /// Writes a file to where the player wants it. If that is the presets folder, it's in the picker.
    pub fn save(&mut self, path: &Path, text: &str) -> Option<Id> {
        match self.library.save(path, text) {
            Ok(Some(place)) => {
                self.arrived(place, "Saved");
                place.preset.map(|nth| Id { pack: place.pack, nth })
            }
            Ok(None) => {
                self.reload();
                self.say(&format!("Saved to {}", path.display()), true);
                None
            }
            Err(e) => {
                self.say(&format!("It could not be saved: {e}"), false);
                None
            }
        }
    }

    /// A pack as a file, under another name.
    pub fn shared(&self, pack: usize, name: &str) -> Option<String> {
        let mut pack = self.library.shelves().get(pack)?.pack.clone();
        pack.name = match clean(name) {
            n if n.is_empty() => pack.name,
            n => n,
        };
        Some(ghostnote_presets::write(&File::Pack(pack), self.about.id))
    }

    fn arrived(&mut self, place: Place, what: &str) {
        self.reload();
        let id = Id { pack: place.pack, nth: place.preset.unwrap_or(0) };
        let name = match place.preset {
            Some(_) => self.get(id).map_or(String::new(), |p| p.name.clone()),
            None => self.pack(id.pack).name.clone(),
        };
        let y = if place.preset.is_some() { self.cell(id)[1] + self.scroll - TITLE } else { self.top(id.pack) };
        self.scroll_to(y);
        self.say(&format!("{what} {name}"), true);
    }

    fn say(&mut self, text: &str, good: bool) {
        self.message = Some((text.to_string(), good, MESSAGE));
    }

    /// Returns whether a message has just gone.
    pub fn tick(&mut self) -> bool {
        match &mut self.message {
            Some((_, _, 0)) => {
                self.message = None;
                true
            }
            Some((_, _, left)) => {
                *left -= 1;
                false
            }
            None => false,
        }
    }

    // ---- where things are ----

    fn height(&self, pack: usize) -> f32 {
        match pack {
            // Its title is always in the bar at first, so it has none of its own.
            0 => SHELF * self.places.iter().map(|p| p.0 + 1).max().unwrap_or(0) as f32 + 6.0,
            _ => TITLE + 14.0 + ROW * self.sounds[pack].len().div_ceil(PER_ROW) as f32,
        }
    }

    /// Where a pack begins, from the top of all of them.
    fn top(&self, pack: usize) -> f32 {
        (0..pack).map(|i| self.height(i)).sum()
    }

    fn total(&self) -> f32 {
        self.top(self.sounds.len()) + 8.0
    }

    /// The part of the view that belongs to a preset, its sleeve in the top left corner.
    fn cell(&self, id: Id) -> [f32; 4] {
        let y = self.top(id.pack) - self.scroll;
        if id.pack == 0 {
            let (shelf, nth) = self.places[id.nth];
            [LEFT + STEP * nth as f32, y + 28.0 + SHELF * shelf as f32, STEP, SHELF - 26.0]
        } else {
            let (row, nth) = (id.nth / PER_ROW, id.nth % PER_ROW);
            [LEFT + STEP * nth as f32, y + TITLE + 14.0 + ROW * row as f32, STEP, ROW - 8.0]
        }
    }

    fn visible(&self) -> impl Iterator<Item = Id> + '_ {
        self.ids().filter(|id| {
            let [_, y, _, h] = self.cell(*id);
            y + h > 0.0 && y < VIEW
        })
    }

    fn buttons(&self) -> Vec<(Button, &'static str, [f32; 4])> {
        let mut x = BOX[2] - LEFT;
        let mut all = Vec::new();
        for (b, text, w) in [(Button::Folder, "Folder", 60.0), (Button::Install, "Install...", 72.0), (Button::Save, "Save sound...", 98.0)] {
            // The browser has no folder to show.
            if b == Button::Folder && self.folder().is_none() {
                continue;
            }
            x -= w;
            all.push((b, text, [x, 9.0, w, 23.0]));
            x -= 6.0;
        }
        all
    }

    /// In the view, next to the title of a pack that isn't the plugin's own.
    fn share(&self, pack: usize) -> [f32; 4] {
        [BOX[2] - LEFT - 72.0, self.top(pack) - self.scroll + 9.0, 72.0, 23.0]
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<Spot> {
        if !inside(BOX, x, y) {
            return None;
        }
        let (x, y) = (x - BOX[0], y - BOX[1]);
        if y < TITLE {
            let b = self.buttons().into_iter().find(|(_, _, b)| inside(*b, x, y));
            let shelf = || self.tabs().iter().position(|(_, b)| inside(*b, x, y));
            return Some(match b {
                Some((b, ..)) => Spot::Button(b),
                None => shelf().map_or(Spot::Blank, Spot::Shelf),
            });
        }
        let y = y - TITLE;
        if x > BOX[2] - 16.0 && self.limit() > 0.0 {
            return Some(Spot::Scrollbar);
        }
        if let Some(id) = self.visible().find(|id| inside(self.cell(*id), x, y)) {
            return Some(Spot::Preset(id));
        }
        let share = (1..self.sounds.len()).find(|&i| inside(self.share(i), x, y));
        Some(share.map_or(Spot::Blank, |i| Spot::Button(Button::Share(i))))
    }

    /// The names of the shelves in the bar, when there are too many to see at once.
    fn tabs(&self) -> Vec<(&str, [f32; 4])> {
        if self.message.is_some() || self.height(0) < VIEW + SHELF {
            return Vec::new();
        }
        let mut x = 190.0;
        let mut tab = |name| {
            let w = str::len(name) as f32 * 6.6 + 18.0;
            x += w + 1.0;
            (name, [x - w - 1.0, 9.0, w, 23.0])
        };
        self.shelves.iter().map(|(name, ..)| tab(name.as_str())).collect()
    }

    /// Scrolls to a shelf.
    pub fn show(&mut self, shelf: usize) {
        self.scroll_to(SHELF * self.shelves[shelf].1 as f32);
    }

    // ---- scrolling ----

    fn limit(&self) -> f32 {
        (self.total() - VIEW).max(0.0)
    }

    fn scroll_to(&mut self, y: f32) {
        self.scroll = y.clamp(0.0, self.limit());
        self.view = None;
    }

    pub fn wheel(&mut self, notches: f32) {
        self.scroll_to(self.scroll - notches * 70.0);
    }

    /// Follows the mouse, which has moved the thumb by `dy`.
    pub fn drag(&mut self, dy: f32) {
        let (_, h) = self.thumb();
        self.scroll_to(self.scroll + dy * self.limit() / (VIEW - 12.0 - h).max(1.0));
    }

    /// Top and height of the scroll bar's thumb in the view.
    fn thumb(&self) -> (f32, f32) {
        let room = VIEW - 12.0;
        let h = (room * VIEW / self.total()).max(36.0);
        (6.0 + (room - h) * self.scroll / self.limit().max(1.0), h)
    }

    // ---- drawing ----

    /// Draws the picker over the window in `c`.
    pub fn draw(&mut self, c: &mut Canvas, now: Option<Id>, hover: Option<Spot>, dragging: bool) -> Option<()> {
        let (scale, fonts) = (c.scale, c.fonts);
        if self.scale != scale {
            self.sleeves.clear();
            self.view = None;
            self.scale = scale;
        }
        if self.view.is_none() {
            self.view = Some(self.paint(now, scale, fonts)?);
        }
        let mut lit = None;
        if let Some(Spot::Preset(id)) = hover {
            lit = Some(self.view.clone()?);
            self.sleeve(&mut Canvas { pm: lit.as_mut()?, scale, fonts }, id, now, true);
        }
        self.bar(c, hover);
        c.copy(lit.as_ref().or(self.view.as_ref())?, BOX[0], BOX[1] + TITLE);
        if let Some(Spot::Button(Button::Share(i))) = hover {
            let [x, y, w, h] = self.share(i);
            if y >= 0.0 && y + h <= VIEW {
                button(c, [BOX[0] + x, BOX[1] + TITLE + y, w, h], "Share...", true);
            }
        }
        if self.limit() > 0.0 {
            let (y, h) = self.thumb();
            let ink = Ink(255, 255, 255, if dragging || hover == Some(Spot::Scrollbar) { 0.45 } else { 0.2 });
            c.round(BOX[0] + BOX[2] - 11.0, BOX[1] + TITLE + y, 5.0, h, 2.5, ink);
        }
        c.outline(BOX[0] + 0.5, BOX[1] + 0.5, BOX[2] - 1.0, BOX[3] - 1.0, 0.0, 1.0, Ink(255, 255, 255, 0.14));
        Some(())
    }

    /// Forgets the picture, when another preset is loaded.
    pub fn redraw(&mut self) {
        self.view = None;
    }

    fn bar(&self, c: &mut Canvas, hover: Option<Spot>) {
        let [x, y, w, _] = BOX;
        c.rect(x, y, w, TITLE, GROUND);
        c.rect(x + LEFT, y + TITLE - 1.0, w - LEFT * 2.0, 1.0, Ink(255, 255, 255, 0.1));
        let buttons = self.buttons();
        let room = buttons.iter().map(|(_, _, b)| b[0]).fold(w, f32::min) - LEFT - 16.0;
        if let Some((text, good, _)) = &self.message {
            let ink = if *good { theme::TEXT_HI } else { Ink::hex(0xe8a07c) };
            let text = c.shorten(12.5, true, text, room);
            c.text(x + LEFT, y + 21.0, 12.5, true, Align::Left, ink, &text);
        } else {
            // The last pack whose own title has gone under the bar.
            let pack = (1..self.sounds.len()).rev().find(|&i| self.top(i) - self.scroll < 12.0 - TITLE).unwrap_or(0);
            let tabs = self.tabs();
            self.title(c, pack, x + LEFT, y + 21.0, if tabs.is_empty() { room } else { 166.0 });
            let row = ((self.scroll + VIEW * 0.4) / SHELF) as usize;
            let now = self.shelves.iter().rposition(|s| s.1 <= row).filter(|_| pack == 0);
            for (i, (name, [tx, ty, tw, th])) in tabs.into_iter().enumerate() {
                let hot = hover == Some(Spot::Shelf(i));
                if hot || now == Some(i) {
                    c.round(x + tx, y + ty, tw, th, 4.0, Ink(255, 255, 255, if hot { 0.12 } else { 0.07 }));
                }
                let ink = if hot || now == Some(i) { theme::TEXT_HI } else { theme::TEXT_SUB };
                c.text(x + tx + tw * 0.5, y + ty + th * 0.5, 11.5, false, Align::Center, ink, name);
            }
        }
        for (b, text, [bx, by, bw, bh]) in buttons {
            button(c, [x + bx, y + by, bw, bh], text, hover == Some(Spot::Button(b)));
        }
    }

    fn title(&self, c: &mut Canvas, pack: usize, x: f32, y: f32, room: f32) {
        let shelf = &self.library.shelves()[pack];
        let mut left = x;
        if shelf.kind() == Kind::BuiltIn {
            left += hardware::ghost(c, x, y, 17.0, theme::TEXT_HI) + 8.0;
        }
        let name = c.shorten(14.0, true, &shelf.pack.name, room * 0.55);
        left += c.text(left, y, 14.0, true, Align::Left, theme::TEXT_HI, &name) + 9.0;
        let count = match shelf.pack.presets.len() {
            1 => "1 preset".to_string(),
            n => format!("{n} presets"),
        };
        let author = &shelf.pack.author;
        let by = if author.is_empty() || *author == shelf.pack.name { count } else { format!("{count} by {author}") };
        let by = c.shorten(11.0, false, &by, x + room - left);
        c.text(left, y + 0.5, 11.0, false, Align::Left, theme::TEXT_SUB, &by);
    }

    fn paint(&mut self, now: Option<Id>, scale: f32, fonts: &Fonts) -> Option<Pixmap> {
        let mut pm = Pixmap::new((BOX[2] * scale).round() as u32, (VIEW * scale).round() as u32)?;
        pm.fill(GROUND.color());
        let seen: Vec<_> = self.visible().collect();
        // Only what is on the screen or was a moment ago: there may be hundreds of them.
        if self.sleeves.len() > 120 {
            let names: Vec<_> = seen.iter().filter_map(|id| self.get(*id)).map(|p| p.name.clone()).collect();
            self.sleeves.retain(|name, _| names.contains(name));
        }
        for id in &seen {
            let name = &self.sounds[id.pack][id.nth].name;
            if !self.sleeves.contains_key(name) {
                self.sleeves.insert(name.clone(), covers::sleeve(name, SIZE, scale, fonts)?);
            }
        }
        let mut c = Canvas { pm: &mut pm, scale, fonts };
        for (title, shelf, nth) in &self.shelves {
            c.text(LEFT + STEP * *nth as f32, 15.0 + SHELF * *shelf as f32 - self.scroll, 11.0, true, Align::Left, theme::TEXT_SUB, title);
        }
        for pack in 1..self.sounds.len() {
            let y = self.top(pack) - self.scroll;
            if y > VIEW || y < -TITLE {
                continue;
            }
            c.rect(LEFT, y, BOX[2] - LEFT * 2.0, 1.0, Ink(255, 255, 255, 0.1));
            self.title(&mut c, pack, LEFT, y + 21.0, BOX[2] - LEFT * 2.0 - 90.0);
            button(&mut c, self.share(pack), "Share...", false);
        }
        for id in seen {
            self.sleeve(&mut c, id, now, false);
        }
        Some(pm)
    }

    fn sleeve(&self, c: &mut Canvas, id: Id, now: Option<Id>, hot: bool) {
        let Some(preset) = self.get(id) else { return };
        let Some(pm) = self.sleeves.get(&preset.name) else { return };
        let [x, y, ..] = self.cell(id);
        let now = now == Some(id);
        // The one that is loaded is half out of its sleeve, the one under the mouse a little.
        let out = if now { 15.0 } else if hot { 7.0 } else { 0.0 };
        if out > 0.0 {
            covers::record(c, x + SIZE * 0.5 + out, y + SIZE * 0.5, covers::accent(&preset.name));
        }
        c.rect(x + 1.0, y + 2.0, SIZE + 1.0, SIZE + 1.5, Ink(0, 0, 0, 0.45));
        c.copy(pm, x, y);
        if hot || now {
            let ink = Ink(255, 255, 255, if hot { 0.95 } else { 0.6 });
            c.outline(x - 0.5, y - 0.5, SIZE + 1.0, SIZE + 1.0, 0.0, 1.5, ink);
        }
    }
}

const GROUND: Ink = Ink::hex(0x1a1a1a);

fn button(c: &mut Canvas, [x, y, w, h]: [f32; 4], text: &str, hot: bool) {
    c.round(x, y, w, h, 4.0, Ink::hex(if hot { 0x444444 } else { 0x2d2d2d }));
    c.outline(x + 0.5, y + 0.5, w - 1.0, h - 1.0, 4.0, 1.0, Ink(255, 255, 255, 0.1));
    c.text(x + w * 0.5, y + h * 0.5, 11.5, false, Align::Center, if hot { theme::TEXT_HI } else { theme::TEXT }, text);
}

type Shelves = Vec<(String, usize, usize)>;

/// Where the shelves and presets of the built-in pack go.
fn arrange(about: &'static About) -> (Shelves, Vec<(usize, usize)>) {
    let sounds = about.sounds();
    let mut shelves: Shelves = Vec::new();
    let mut counts: Vec<usize> = Vec::new();
    let mut row = 0;
    let mut places = Vec::new();
    for p in sounds {
        let i = match about.shelves {
            Some(all) => {
                if shelves.is_empty() {
                    shelves = all.iter().map(|s| (s.title.to_string(), s.row, s.column)).collect();
                    counts = vec![0; all.len()];
                }
                all.iter().position(|s| s.groups.contains(&p.group.as_str())).unwrap_or(0)
            }
            None => shelves.iter().position(|s| s.0 == p.group).unwrap_or_else(|| {
                let count = sounds.iter().filter(|q| q.group == p.group).count();
                shelves.push((p.group.clone(), row, 0));
                counts.push(0);
                row += count.div_ceil(PER_ROW);
                shelves.len() - 1
            }),
        };
        let at = shelves[i].2 + counts[i];
        counts[i] += 1;
        places.push((shelves[i].1 + at / PER_ROW, at % PER_ROW));
    }
    (shelves, places)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::Values;
    use crate::sample::ABOUT;

    fn picker() -> Picker {
        Picker::new(&ABOUT, None)
    }

    fn pack(name: &str, count: usize) -> String {
        let values = Values::new(ABOUT.params);
        let presets = (0..count).map(|i| ABOUT.capture(&format!("{name} {i}"), &values)).collect();
        ghostnote_presets::write(&File::Pack(Pack { name: name.into(), author: "Ann".into(), presets }), ABOUT.id)
    }

    /// Clicks in the middle of a preset's sleeve.
    fn click(p: &Picker, id: Id) -> Option<Spot> {
        let [x, y, ..] = p.cell(id);
        p.hit(BOX[0] + x + SIZE * 0.5, BOX[1] + TITLE + y + SIZE * 0.5)
    }

    #[test]
    fn every_built_in_preset_has_its_own_place_without_scrolling() {
        let p = picker();
        assert_eq!(p.limit(), 0.0);
        for id in p.ids() {
            let [x, y, w, _] = p.cell(id);
            assert!(x >= 0.0 && x + w <= BOX[2] && y >= 0.0 && y + SIZE <= VIEW, "{id:?}");
            assert_eq!(click(&p, id), Some(Spot::Preset(id)));
        }
    }

    #[test]
    fn installed_packs_can_be_scrolled_to_and_clicked() {
        let mut p = picker();
        p.install(&pack("One", 30));
        p.install(&pack("Two", 3));
        assert_eq!(p.sounds.len(), 3);
        for id in p.ids().collect::<Vec<_>>() {
            p.scroll_to(0.0);
            p.scroll_to(p.cell(id)[1] - 100.0);
            assert_eq!(click(&p, id), Some(Spot::Preset(id)));
        }
        let share = p.share(2);
        assert_eq!(p.hit(BOX[0] + share[0] + 5.0, BOX[1] + TITLE + share[1] + 5.0), Some(Spot::Button(Button::Share(2))));
        p.wheel(1000.0);
        assert_eq!(p.scroll, 0.0);
        p.wheel(-1000.0);
        assert_eq!(p.scroll, p.limit());
        let last = Id { pack: 2, nth: 2 };
        assert_eq!(p.step(Some(last), 1), Some(Id { pack: 0, nth: 0 }));
        assert_eq!(p.step(Some(Id { pack: 0, nth: 0 }), -1), Some(last));
    }

    #[test]
    fn a_shared_pack_installs_elsewhere() {
        let mut p = picker();
        p.install(&pack("One", 2));
        let mut q = picker();
        q.install(&p.shared(1, "Renamed").expect("a pack"));
        assert_eq!((q.pack(1).name.as_str(), q.pack(1).author.as_str(), q.sounds[1].len()), ("Renamed", "Ann", 2));
    }
}
