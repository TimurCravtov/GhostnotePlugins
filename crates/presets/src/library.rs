//! The presets a player has: the ones that come with the plugin and those in their presets folder.
//!
//! ```text
//! Documents/Ghostnote/Presets/Guitar/
//!   Late Night.gnpreset      a sound saved or installed on its own
//!   Rainy Days.gnpack        a pack
//!   Live set/                a folder of .gnpreset files is a pack too
//! ```

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::{Error, File, MAX_BYTES, Pack, clean, read};

pub const PRESET_FILE: &str = "gnpreset";
pub const PACK_FILE: &str = "gnpack";
/// What the presets that are in no pack are listed under.
pub const LOOSE: &str = "My presets";

/// More files than this are left out, so that a wrong folder can't stall the plugin.
const MAX_FILES: usize = 2000;

pub struct Library {
    plugin: &'static str,
    /// Without one, presets are only remembered.
    folder: Option<PathBuf>,
    shelves: Vec<Shelf>,
}

pub struct Shelf {
    pub pack: Pack,
    /// The file each preset is in; none for those that come with the plugin or are only remembered.
    files: Vec<PathBuf>,
    kind: Kind,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    BuiltIn,
    /// Presets on their own.
    Loose,
    Pack,
}

/// Where something new ended up.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Place {
    pub pack: usize,
    /// None for a whole pack.
    pub preset: Option<usize>,
    /// The very same thing was there before.
    pub known: bool,
}

#[derive(Debug)]
pub enum InstallError {
    File(Error),
    Disk(io::Error),
}

impl std::fmt::Display for InstallError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            InstallError::File(e) => e.fmt(f),
            InstallError::Disk(e) => write!(f, "The preset could not be saved: {e}"),
        }
    }
}

impl Shelf {
    pub fn kind(&self) -> Kind {
        self.kind
    }
}

impl Library {
    pub fn new(plugin: &'static str, built_in: Pack, folder: Option<PathBuf>) -> Self {
        let mut lib = Self { plugin, folder, shelves: vec![Shelf { pack: built_in, files: Vec::new(), kind: Kind::BuiltIn }] };
        lib.refresh();
        lib
    }

    /// The packs: the plugin's own, then single presets, then the installed ones by name.
    pub fn shelves(&self) -> &[Shelf] {
        &self.shelves
    }

    pub fn folder(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    /// Reads the folder again. Files that are no presets for this plugin are left out.
    pub fn refresh(&mut self) {
        let Some(folder) = &self.folder else { return };
        let mut budget = MAX_FILES;
        let mut loose = Shelf { pack: pack(LOOSE), files: Vec::new(), kind: Kind::Loose };
        let mut packs = Vec::new();
        for path in list(folder) {
            if path.is_dir() {
                let name = clean(&path.file_name().unwrap_or_default().to_string_lossy());
                let mut own = Shelf { pack: pack(&name), files: Vec::new(), kind: Kind::Pack };
                for path in list(&path) {
                    self.take(&path, &mut own, &mut packs, &mut budget);
                }
                if !own.pack.presets.is_empty() {
                    packs.push(own);
                }
            } else {
                self.take(&path, &mut loose, &mut packs, &mut budget);
            }
        }
        packs.sort_by_key(|s| s.pack.name.to_lowercase());
        self.shelves.truncate(1);
        if !loose.pack.presets.is_empty() {
            self.shelves.push(loose);
        }
        self.shelves.extend(packs);
    }

    fn take(&self, path: &Path, loose: &mut Shelf, packs: &mut Vec<Shelf>, budget: &mut usize) {
        let known = [PRESET_FILE, PACK_FILE].iter().any(|e| path.extension().is_some_and(|x| x.eq_ignore_ascii_case(e)));
        if !known || *budget == 0 {
            return;
        }
        *budget -= 1;
        match open(path).map(|text| read(&text, self.plugin)) {
            Ok(Ok(File::Preset(p))) => {
                loose.pack.presets.push(p);
                loose.files.push(path.to_path_buf());
            }
            Ok(Ok(File::Pack(p))) => packs.push(Shelf { pack: p, files: vec![path.to_path_buf()], kind: Kind::Pack }),
            _ => {}
        }
    }

    /// Adds a preset or a pack from anywhere. Never replaces a file: a namesake gets a number.
    pub fn install(&mut self, text: &str) -> Result<Place, InstallError> {
        let file = read(text, self.plugin).map_err(InstallError::File)?;
        let Some(folder) = &self.folder else { return Ok(self.remember(file)) };
        let (name, extension) = match &file {
            File::Preset(p) => (&p.name, PRESET_FILE),
            File::Pack(p) => (&p.name, PACK_FILE),
        };
        fs::create_dir_all(folder).map_err(InstallError::Disk)?;
        let stem = file_stem(name);
        let mut n = 1;
        let (path, known) = loop {
            let path = folder.join(if n == 1 { format!("{stem}.{extension}") } else { format!("{stem} {n}.{extension}") });
            match fs::OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut f) => {
                    if let Err(e) = f.write_all(text.as_bytes()) {
                        drop(f);
                        // Half a file, and ours.
                        let _ = fs::remove_file(&path);
                        return Err(InstallError::Disk(e));
                    }
                    break (path, false);
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                    if open(&path).is_ok_and(|old| old == text) {
                        break (path, true);
                    }
                    n += 1;
                }
                Err(e) => return Err(InstallError::Disk(e)),
            }
        };
        self.refresh();
        let place = self.find(&path).ok_or_else(|| InstallError::Disk(io::ErrorKind::NotFound.into()))?;
        Ok(Place { known, ..place })
    }

    /// Writes `text` to a file the player chose, replacing what is there.
    pub fn save(&mut self, path: &Path, text: &str) -> io::Result<Option<Place>> {
        // Through a second file, so that a full disk doesn't destroy the old one.
        let mut temporary = path.as_os_str().to_owned();
        temporary.push(".new");
        let done = fs::write(&temporary, text).and_then(|()| fs::rename(&temporary, path));
        if done.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        done?;
        self.refresh();
        Ok(self.find(path))
    }

    fn find(&self, path: &Path) -> Option<Place> {
        self.shelves.iter().enumerate().find_map(|(pack, s)| {
            let i = s.files.iter().position(|f| f == path)?;
            // A pack in one file has one entry here, whatever it holds.
            let single = path.extension().is_some_and(|x| x.eq_ignore_ascii_case(PRESET_FILE));
            Some(Place { pack, preset: single.then_some(i), known: false })
        })
    }

    fn remember(&mut self, file: File) -> Place {
        match file {
            File::Preset(p) => {
                if self.shelves.get(1).is_none_or(|s| s.kind != Kind::Loose) {
                    self.shelves.insert(1, Shelf { pack: pack(LOOSE), files: Vec::new(), kind: Kind::Loose });
                }
                let presets = &mut self.shelves[1].pack.presets;
                let old = presets.iter().position(|q| *q == p);
                let at = old.unwrap_or(presets.len());
                if old.is_none() {
                    presets.push(p);
                }
                Place { pack: 1, preset: Some(at), known: old.is_some() }
            }
            File::Pack(p) => {
                let old = self.shelves.iter().position(|s| s.pack == p);
                if old.is_none() {
                    self.shelves.push(Shelf { pack: p, files: Vec::new(), kind: Kind::Pack });
                }
                Place { pack: old.unwrap_or(self.shelves.len() - 1), preset: None, known: old.is_some() }
            }
        }
    }
}

fn pack(name: &str) -> Pack {
    Pack { name: name.to_string(), author: String::new(), presets: Vec::new() }
}

/// The entries of a folder by name, or nothing if it can't be read.
fn list(folder: &Path) -> Vec<PathBuf> {
    let mut all: Vec<_> = fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).collect();
    all.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    all
}

/// Reads a file that may be anything, but not more of it than a preset can have.
pub fn open(path: &Path) -> io::Result<String> {
    let info = fs::metadata(path)?;
    if !info.is_file() || info.len() > MAX_BYTES as u64 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    fs::read_to_string(path)
}

/// A file name for `name` that every system accepts, without its extension.
pub fn file_stem(name: &str) -> String {
    let safe: String = clean(name).chars().map(|c| if r#"<>:"/\|?*"#.contains(c) { '-' } else { c }).collect();
    let safe = safe.trim_matches(|c| c == '.' || c == ' ');
    // Names that Windows keeps for devices, whatever comes after the first dot.
    let first = safe.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let numbered = |s: &str| first.len() == 4 && first.starts_with(s) && first.ends_with(|c: char| c.is_ascii_digit());
    let device = ["CON", "PRN", "AUX", "NUL"].contains(&first.as_str()) || numbered("COM") || numbered("LPT");
    match safe {
        "" => "Preset".to_string(),
        _ if device => format!("_{safe}"),
        _ => safe.to_string(),
    }
}

/// `Documents/Ghostnote/Presets/<plugin>`. It may not exist yet.
pub fn default_folder(plugin: &str) -> Option<PathBuf> {
    Some(documents()?.join("Ghostnote").join("Presets").join(plugin))
}

#[cfg(windows)]
fn documents() -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{FOLDERID_Documents, SHGetKnownFolderPath};

    // The folder may be somewhere else than in the user's home, OneDrive for one.
    let mut wide = std::ptr::null_mut();
    unsafe {
        let ok = SHGetKnownFolderPath(&FOLDERID_Documents, 0, std::ptr::null_mut(), &mut wide) == 0;
        let path = (ok && !wide.is_null()).then(|| {
            let len = (0..).take_while(|&i| *wide.add(i) != 0).count();
            PathBuf::from(std::ffi::OsString::from_wide(std::slice::from_raw_parts(wide, len)))
        });
        CoTaskMemFree(wide as *const _);
        path
    }
}

#[cfg(not(windows))]
fn documents() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("HOME")?).join("Documents"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Preset, Value, write};

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("ghostnote-presets-{}-{name}", std::process::id()));
            fs::create_dir_all(&path).expect("a folder");
            Self(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn sound(name: &str, tone: f64) -> Preset {
        Preset { name: name.into(), author: String::new(), category: String::new(), values: vec![("Tone".into(), Value::Number(tone))] }
    }

    fn preset(name: &str, tone: f64) -> String {
        write(&File::Preset(sound(name, tone)), "test")
    }

    fn own() -> Pack {
        Pack { presets: vec![sound("First", 1.0)], ..pack("Own") }
    }

    fn names(l: &Library) -> Vec<(&str, Vec<&str>)> {
        l.shelves().iter().map(|s| (s.pack.name.as_str(), s.pack.presets.iter().map(|p| p.name.as_str()).collect())).collect()
    }

    #[test]
    fn the_folder_is_read_in_a_steady_order() {
        let f = Folder::new("read");
        let put = |name: &str, text: &str| {
            let path = f.0.join(name);
            fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
            fs::write(path, text).expect("a file");
        };
        put("b.gnpreset", &preset("B", 1.0));
        put("A.GNPRESET", &preset("A", 1.0));
        put("Live set/one.gnpreset", &preset("One", 1.0));
        put("Live set/deeper/two.gnpreset", &preset("Two", 1.0));
        put("z.gnpack", &write(&File::Pack(Pack { presets: vec![sound("Q", 1.0)], ..pack("Autumn") }), "test"));
        put("synth.gnpreset", &write(&File::Preset(sound("S", 1.0)), "synth"));
        put("broken.gnpreset", "{");
        put("notes.txt", "hello");
        fs::write(f.0.join("bytes.gnpreset"), [0xff, 0xfe, 0]).expect("a file");
        let l = Library::new("test", own(), Some(f.0.clone()));
        assert_eq!(
            names(&l),
            [("Own", vec!["First"]), (LOOSE, vec!["A", "B"]), ("Autumn", vec!["Q"]), ("Live set", vec!["One"])]
        );
    }

    #[test]
    fn installing_never_replaces_anything() {
        let f = Folder::new("install");
        // The folder doesn't exist yet the first time.
        let folder = f.0.join("new");
        let mut l = Library::new("test", own(), Some(folder.clone()));
        let a = l.install(&preset("Same", 1.0)).expect("installed");
        assert_eq!(a, Place { pack: 1, preset: Some(0), known: false });
        assert!(l.install(&preset("Same", 1.0)).expect("installed").known);
        let b = l.install(&preset("Same", 2.0)).expect("installed");
        assert_eq!((b.preset, b.known), (Some(0), false), "\"Same 2\" comes before \"Same.\"");
        assert_eq!(fs::read_dir(&folder).expect("a folder").count(), 2);
        assert_eq!(fs::read_to_string(folder.join("Same.gnpreset")).expect("a file"), preset("Same", 1.0));
        let pack = write(&File::Pack(Pack { presets: vec![sound("Q", 1.0)], ..pack("../../Out: side") }), "test");
        assert_eq!(l.install(&pack).expect("installed"), Place { pack: 2, preset: None, known: false });
        assert!(folder.join("-..-Out- side.gnpack").is_file(), "{:?}", list(&folder));
        assert!(matches!(l.install("{}"), Err(InstallError::File(Error::NotAPreset))));
    }

    #[test]
    fn saving_replaces_the_chosen_file() {
        let f = Folder::new("save");
        let mut l = Library::new("test", own(), Some(f.0.clone()));
        let path = f.0.join("Mine.gnpreset");
        for tone in [1.0, 2.0] {
            let place = l.save(&path, &preset("Mine", tone)).expect("saved");
            assert_eq!(place, Some(Place { pack: 1, preset: Some(0), known: false }));
        }
        assert_eq!(l.shelves()[1].pack.presets, [sound("Mine", 2.0)]);
        assert_eq!(fs::read_dir(&f.0).expect("a folder").count(), 1);
        let elsewhere = Folder::new("elsewhere");
        assert_eq!(l.save(&elsewhere.0.join("x.gnpreset"), &preset("X", 1.0)).expect("saved"), None);
    }

    #[test]
    fn without_a_folder_presets_are_remembered() {
        let mut l = Library::new("test", own(), None);
        let pack = write(&File::Pack(Pack { presets: vec![sound("Q", 1.0)], ..pack("Autumn") }), "test");
        assert_eq!(l.install(&pack).expect("installed").pack, 1);
        assert_eq!(l.install(&preset("A", 1.0)).expect("installed"), Place { pack: 1, preset: Some(0), known: false });
        assert!(l.install(&preset("A", 1.0)).expect("installed").known);
        assert_eq!(names(&l), [("Own", vec!["First"]), (LOOSE, vec!["A"]), ("Autumn", vec!["Q"])]);
    }

    #[test]
    fn file_names_are_safe_everywhere() {
        for (name, file) in [("Late Night", "Late Night"), ("a/b\\c:d", "a-b-c-d"), ("..", "Preset"), ("con", "_con"), ("COM1.x", "_COM1.x"), ("Ночь.", "Ночь")] {
            assert_eq!(file_stem(name), file);
        }
    }
}
