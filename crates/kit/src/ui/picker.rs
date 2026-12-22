//! The preset picker: a list of every pack, and the buttons to save and install presets.
//!
//! A bar on top names the pack in view and holds the buttons; the packs scroll below it.

use std::collections::HashMap;
use std::path::Path;

use ghostnote_presets::library::{InstallError, Kind, Library, Place};
use ghostnote_presets::{File, Pack, clean};
use tiny_skia::Pixmap;

use super::covers;
use super::paint::*;
use super::{HEIGHT, WIDTH, hardware, inside};
use crate::About;
use crate::params::Values;
use crate::presets::Preset;

/// The most room there is; with few presets it's less high.
pub const BOX: [f32; 4] = [12.0, 46.0, WIDTH - 24.0, HEIGHT - 60.0];
/// Height of the bar, and of the title of a pack.
const TITLE: f32 = 40.0;
const COLUMNS: usize = 4;
const LEFT: f32 = 24.0;
const STEP: f32 = (BOX[2] - LEFT * 2.0 + GAP) / COLUMNS as f32;
/// Between two columns.
const GAP: f32 = 14.0;
/// Height of a line of the list, and of the small sleeve in it.
const LINE: f32 = 24.0;
const SLEEVE: f32 = 18.0;
/// Above and below the lines of a pack.
const EDGE: f32 = 10.0;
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
    /// Nothing to click, but still the picker.
    Blank,
}

/// Which presets of the built-in pack go together: those in `groups`, under the shelves before it in
/// the same column.
#[derive(Clone, Debug)]
pub struct Shelf {
    pub title: &'static str,
    pub groups: &'static [&'static str],
    pub column: usize,
}

/// A column and a line in it.
type Spots = Vec<(usize, usize)>;

pub struct Picker {
    about: &'static About,
    /// The titles of the built-in pack's shelves and where they are.
    shelves: Vec<(String, (usize, usize))>,
    /// Where each built-in preset is.
    places: Spots,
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
            0 => EDGE * 2.0 + LINE * self.places.iter().map(|p| p.1 + 1).max().unwrap_or(0) as f32,
            _ => TITLE + EDGE + LINE * self.lines(pack) as f32,
        }
    }

    /// How many lines an installed pack has in each column.
    fn lines(&self, pack: usize) -> usize {
        self.sounds[pack].len().div_ceil(COLUMNS)
    }

    /// Where a pack begins, from the top of all of them.
    fn top(&self, pack: usize) -> f32 {
        (0..pack).map(|i| self.height(i)).sum()
    }

    fn total(&self) -> f32 {
        self.top(self.sounds.len())
    }

    /// Height of the part below the bar.
    fn room(&self) -> f32 {
        self.total().min(BOX[3] - TITLE)
    }

    fn frame(&self) -> [f32; 4] {
        [BOX[0], BOX[1], BOX[2], TITLE + self.room()]
    }

    /// The line of a preset in the view.
    fn cell(&self, id: Id) -> [f32; 4] {
        let y = self.top(id.pack) - self.scroll;
        let (column, line, y) = if id.pack == 0 {
            let (column, line) = self.places[id.nth];
            (column, line, y + EDGE)
        } else {
            let lines = self.lines(id.pack);
            (id.nth / lines, id.nth % lines, y + TITLE)
        };
        [LEFT + STEP * column as f32, y + LINE * line as f32, STEP - GAP, LINE]
    }

    fn visible(&self) -> impl Iterator<Item = Id> + '_ {
        self.ids().filter(|id| {
            let [_, y, _, h] = self.cell(*id);
            y + h > 0.0 && y < self.room()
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
        if !inside(self.frame(), x, y) {
            return None;
        }
        let (x, y) = (x - BOX[0], y - BOX[1]);
        if y < TITLE {
            let b = self.buttons().into_iter().find(|(_, _, b)| inside(*b, x, y));
            return Some(b.map_or(Spot::Blank, |(b, ..)| Spot::Button(b)));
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

    // ---- scrolling ----

    fn limit(&self) -> f32 {
        self.total() - self.room()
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
        self.scroll_to(self.scroll + dy * self.limit() / (self.room() - 12.0 - h).max(1.0));
    }

    /// Top and height of the scroll bar's thumb in the view.
    fn thumb(&self) -> (f32, f32) {
        let room = self.room() - 12.0;
        let h = (room * self.room() / self.total()).max(36.0);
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
            self.line(&mut Canvas { pm: lit.as_mut()?, scale, fonts }, id, now, true);
        }
        self.bar(c, hover);
        c.copy(lit.as_ref().or(self.view.as_ref())?, BOX[0], BOX[1] + TITLE);
        if let Some(Spot::Button(Button::Share(i))) = hover {
            let [x, y, w, h] = self.share(i);
            if y >= 0.0 && y + h <= self.room() {
                button(c, [BOX[0] + x, BOX[1] + TITLE + y, w, h], "Share...", true);
            }
        }
        if self.limit() > 0.0 {
            let (y, h) = self.thumb();
            let ink = Ink(255, 255, 255, if dragging || hover == Some(Spot::Scrollbar) { 0.45 } else { 0.2 });
            c.round(BOX[0] + BOX[2] - 11.0, BOX[1] + TITLE + y, 5.0, h, 2.5, ink);
        }
        let [x, y, w, h] = self.frame();
        c.outline(x + 0.5, y + 0.5, w - 1.0, h - 1.0, 0.0, 1.0, Ink(255, 255, 255, 0.14));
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
            self.title(c, pack, x + LEFT, y + 21.0, room);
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
        let mut pm = Pixmap::new((BOX[2] * scale).round() as u32, (self.room() * scale).round() as u32)?;
        pm.fill(GROUND.color());
        let seen: Vec<_> = self.visible().collect();
        // Only what is on the screen or was a moment ago: there may be hundreds of them.
        if self.sleeves.len() > 400 {
            let names: Vec<_> = seen.iter().filter_map(|id| self.get(*id)).map(|p| p.name.clone()).collect();
            self.sleeves.retain(|name, _| names.contains(name));
        }
        for id in &seen {
            let name = &self.sounds[id.pack][id.nth].name;
            if !self.sleeves.contains_key(name) {
                self.sleeves.insert(name.clone(), covers::sleeve(name, SLEEVE, scale, fonts)?);
            }
        }
        let mut c = Canvas { pm: &mut pm, scale, fonts };
        for (title, (column, line)) in &self.shelves {
            let y = EDGE + LINE * (*line as f32 + 0.5) - self.scroll;
            c.text(LEFT + STEP * *column as f32, y, 11.0, true, Align::Left, theme::TEXT_SUB, title);
        }
        for pack in 1..self.sounds.len() {
            let y = self.top(pack) - self.scroll;
            if y > self.room() || y < -TITLE {
                continue;
            }
            c.rect(LEFT, y, BOX[2] - LEFT * 2.0, 1.0, Ink(255, 255, 255, 0.1));
            self.title(&mut c, pack, LEFT, y + 21.0, BOX[2] - LEFT * 2.0 - 90.0);
            button(&mut c, self.share(pack), "Share...", false);
        }
        for id in seen {
            self.line(&mut c, id, now, false);
        }
        Some(pm)
    }

    fn line(&self, c: &mut Canvas, id: Id, now: Option<Id>, hot: bool) {
        let Some(preset) = self.get(id) else { return };
        let Some(pm) = self.sleeves.get(&preset.name) else { return };
        let [x, y, w, h] = self.cell(id);
        let now = now == Some(id);
        if hot || now {
            c.round(x - 6.0, y + 0.5, w + 6.0, h - 1.0, 4.0, Ink(255, 255, 255, if now { 0.13 } else { 0.07 }));
        }
        c.copy(pm, x, y + (h - SLEEVE) * 0.5);
        let ink = if hot || now { theme::TEXT_HI } else { theme::TEXT };
        let left = SLEEVE + 9.0;
        let name = c.shorten(12.5, now, &preset.name, w - left - 6.0);
        c.text(x + left, y + h * 0.5, 12.5, now, Align::Left, ink, &name);
    }
}

const GROUND: Ink = Ink::hex(0x1a1a1a);

fn button(c: &mut Canvas, [x, y, w, h]: [f32; 4], text: &str, hot: bool) {
    c.round(x, y, w, h, 4.0, Ink::hex(if hot { 0x444444 } else { 0x2d2d2d }));
    c.outline(x + 0.5, y + 0.5, w - 1.0, h - 1.0, 4.0, 1.0, Ink(255, 255, 255, 0.1));
    c.text(x + w * 0.5, y + h * 0.5, 11.5, false, Align::Center, if hot { theme::TEXT_HI } else { theme::TEXT }, text);
}

/// Puts the shelves of the built-in pack into columns, and each preset on its shelf.
fn arrange(about: &'static About) -> (Vec<(String, (usize, usize))>, Spots) {
    let sounds = about.sounds();
    let shelves: Vec<(String, Vec<&str>, Option<usize>)> = match about.shelves {
        Some(all) => all.iter().map(|s| (s.title.to_string(), s.groups.to_vec(), Some(s.column))).collect(),
        None => {
            let mut groups: Vec<&str> = Vec::new();
            for p in sounds {
                if !groups.contains(&p.group.as_str()) {
                    groups.push(&p.group);
                }
            }
            groups.into_iter().map(|g| (g.to_string(), vec![g], None)).collect()
        }
    };
    // Lines used in each column so far.
    let mut used = [0; COLUMNS];
    let mut titles = Vec::new();
    let mut places = vec![(0, 0); sounds.len()];
    for (title, groups, column) in shelves {
        let column = column.unwrap_or_else(|| (0..COLUMNS).min_by_key(|c| used[*c]).unwrap_or(0)).min(COLUMNS - 1);
        // An empty line between two shelves.
        let mut line = if used[column] > 0 { used[column] + 1 } else { 0 };
        titles.push((title, (column, line)));
        for (place, _) in places.iter_mut().zip(sounds).filter(|(_, p)| groups.contains(&p.group.as_str())) {
            line += 1;
            *place = (column, line);
        }
        used[column] = line + 1;
    }
    (titles, places)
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

    /// Clicks in the middle of a preset's line.
    fn click(p: &Picker, id: Id) -> Option<Spot> {
        let [x, y, w, h] = p.cell(id);
        p.hit(BOX[0] + x + w * 0.5, BOX[1] + TITLE + y + h * 0.5)
    }

    #[test]
    fn every_built_in_preset_has_its_own_place_without_scrolling() {
        let p = picker();
        assert_eq!(p.limit(), 0.0);
        for id in p.ids() {
            let [x, y, w, h] = p.cell(id);
            assert!(x >= 0.0 && x + w <= BOX[2] && y >= 0.0 && y + h <= p.room(), "{id:?}");
            assert_eq!(click(&p, id), Some(Spot::Preset(id)));
        }
    }

    #[test]
    fn installed_packs_can_be_scrolled_to_and_clicked() {
        let mut p = picker();
        p.install(&pack("One", 90));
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
