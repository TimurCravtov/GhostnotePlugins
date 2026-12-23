//! macOS' own dialogs for preset files.

use std::path::{Path, PathBuf};

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSModalResponseOK, NSOpenPanel, NSSavePanel, NSWorkspace};
use objc2_foundation::{NSArray, NSString, NSURL};

/// Dialogs stand on their own here; they only have to be opened on the main thread.
pub type Owner = MainThreadMarker;

fn prepare(panel: &NSSavePanel, folder: &Path, title: &str, endings: &[&str]) {
    let endings: Vec<_> = endings.iter().map(|e| NSString::from_str(e)).collect();
    panel.setDirectoryURL(Some(&url(folder)));
    // Open panels have no title bar any more, but both show the message.
    panel.setTitle(Some(&NSString::from_str(title)));
    panel.setMessage(Some(&NSString::from_str(title)));
    // Its successor wants types that a program has declared, which a plugin can't.
    #[allow(deprecated)]
    panel.setAllowedFileTypes(Some(&NSArray::from_retained_slice(&endings)));
}

fn url(path: &Path) -> Retained<NSURL> {
    NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()))
}

pub fn path(url: &NSURL) -> Option<PathBuf> {
    url.isFileURL().then(|| url.path()).flatten().map(|p| PathBuf::from(p.to_string()))
}

/// Where to save a preset or pack.
pub fn save(owner: Owner, folder: &Path, name: &str, pack: bool) -> Option<PathBuf> {
    use ghostnote_presets::library::{PACK_FILE, PRESET_FILE, file_stem};
    let (title, ending) = if pack { ("Share as a preset pack", PACK_FILE) } else { ("Save this sound", PRESET_FILE) };
    let panel = NSSavePanel::savePanel(owner);
    prepare(&panel, folder, title, &[ending]);
    panel.setNameFieldStringValue(&NSString::from_str(&file_stem(name)));
    if panel.runModal() != NSModalResponseOK {
        return None;
    }
    super::with_ending(&path(&*panel.URL()?)?, ending)
}

/// Preset files to install.
pub fn open(owner: Owner, folder: &Path) -> Vec<PathBuf> {
    use ghostnote_presets::library::{PACK_FILE, PRESET_FILE};
    let panel = NSOpenPanel::openPanel(owner);
    prepare(&panel, folder, "Install presets", &[PRESET_FILE, PACK_FILE]);
    panel.setAllowsMultipleSelection(true);
    if panel.runModal() != NSModalResponseOK {
        return Vec::new();
    }
    panel.URLs().iter().filter_map(|u| path(&u)).collect()
}

pub fn show(_owner: Owner, folder: &Path) {
    NSWorkspace::sharedWorkspace().openURL(&url(folder));
}
