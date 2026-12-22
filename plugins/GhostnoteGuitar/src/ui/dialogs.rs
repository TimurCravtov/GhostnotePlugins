//! Windows' own dialogs for preset files, and files dropped on the window.
//!
//! A dialog runs its own message loop: the editor must not be borrowed while one is open.

use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, GetSaveFileNameW, OFN_ALLOWMULTISELECT, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY,
    OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows_sys::Win32::UI::Shell::{DragFinish, DragQueryFileW, HDROP, ShellExecuteW};
use windows_sys::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, SW_SHOWNORMAL};

fn wide(s: &Path) -> Vec<u16> {
    s.as_os_str().encode_wide().chain([0]).collect()
}

/// Runs a dialog with room for `size` characters of file names and returns what it filled in.
fn ask(hwnd: HWND, folder: &Path, title: &str, filter: &str, name: &str, size: usize, save: Option<&str>) -> Option<Vec<u16>> {
    let text = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (folder, title) = (wide(folder), text(title));
    // Pairs of a description and a pattern, each ended by a zero, and one more at the end.
    let filter: Vec<u16> = filter.split('|').flat_map(text).chain([0]).collect();
    let extension = save.map(text);
    let mut file = text(name);
    file.resize(size.max(file.len()), 0);
    let mut dialog: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    dialog.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    dialog.hwndOwner = unsafe { GetAncestor(hwnd, GA_ROOT) };
    dialog.lpstrFilter = filter.as_ptr();
    dialog.lpstrFile = file.as_mut_ptr();
    dialog.nMaxFile = file.len() as u32;
    dialog.lpstrInitialDir = folder.as_ptr();
    dialog.lpstrTitle = title.as_ptr();
    // The host's working directory is none of our business.
    dialog.Flags = OFN_EXPLORER | OFN_NOCHANGEDIR | OFN_HIDEREADONLY | OFN_PATHMUSTEXIST;
    let done = if let Some(e) = &extension {
        dialog.lpstrDefExt = e.as_ptr();
        dialog.Flags |= OFN_OVERWRITEPROMPT;
        unsafe { GetSaveFileNameW(&mut dialog) }
    } else {
        dialog.Flags |= OFN_FILEMUSTEXIST | OFN_ALLOWMULTISELECT;
        unsafe { GetOpenFileNameW(&mut dialog) }
    };
    (done != 0).then_some(file)
}

/// Where to save a preset or pack.
pub fn save(hwnd: HWND, folder: &Path, name: &str, pack: bool) -> Option<PathBuf> {
    use ghostnote_presets::library::{PACK_FILE, PRESET_FILE, file_stem};
    let (title, filter, extension) = if pack {
        ("Share as a preset pack", "Preset pack (*.gnpack)|*.gnpack", PACK_FILE)
    } else {
        ("Save this sound", "Preset (*.gnpreset)|*.gnpreset", PRESET_FILE)
    };
    let file = ask(hwnd, folder, title, filter, &file_stem(name), 4096, Some(extension))?;
    let len = file.iter().position(|c| *c == 0)?;
    let path = PathBuf::from(OsString::from_wide(&file[..len]));
    // Without the right ending the plugin would never find it again.
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case(extension)) {
        return Some(path);
    }
    let mut path = path.into_os_string();
    path.push(".");
    path.push(extension);
    let path = PathBuf::from(path);
    // Windows asked about replacing the other name, not this one.
    (!path.exists()).then_some(path)
}

/// Preset files to install.
pub fn open(hwnd: HWND, folder: &Path) -> Vec<PathBuf> {
    let filter = "Presets and packs (*.gnpreset, *.gnpack)|*.gnpreset;*.gnpack|All files|*.*";
    ask(hwnd, folder, "Install presets", filter, "", 32768, None).map_or(Vec::new(), |file| chosen(&file))
}

/// One path, or a folder followed by the names of several files in it.
fn chosen(file: &[u16]) -> Vec<PathBuf> {
    let mut parts = file.split(|c| *c == 0).take_while(|p| !p.is_empty()).map(|p| PathBuf::from(OsString::from_wide(p)));
    let Some(first) = parts.next() else { return Vec::new() };
    let names: Vec<_> = parts.collect();
    if names.is_empty() { vec![first] } else { names.iter().map(|n| first.join(n)).collect() }
}

pub fn show(hwnd: HWND, folder: &Path) {
    let verb: Vec<u16> = "open".encode_utf16().chain([0]).collect();
    let none = std::ptr::null();
    unsafe { ShellExecuteW(GetAncestor(hwnd, GA_ROOT), verb.as_ptr(), wide(folder).as_ptr(), none, none, SW_SHOWNORMAL) };
}

/// The files of a `WM_DROPFILES`.
pub fn dropped(drop: HDROP) -> Vec<PathBuf> {
    let count = unsafe { DragQueryFileW(drop, u32::MAX, std::ptr::null_mut(), 0) };
    let files = (0..count)
        .map(|i| {
            let len = unsafe { DragQueryFileW(drop, i, std::ptr::null_mut(), 0) } as usize;
            let mut path = vec![0; len + 1];
            unsafe { DragQueryFileW(drop, i, path.as_mut_ptr(), path.len() as u32) };
            PathBuf::from(OsString::from_wide(&path[..len]))
        })
        .collect();
    unsafe { DragFinish(drop) };
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_or_several_files_are_told_apart() {
        let chosen = |s: &str| chosen(&s.encode_utf16().collect::<Vec<_>>());
        assert_eq!(chosen("C:\\a\\b.gnpack\0\0\0"), [PathBuf::from("C:\\a\\b.gnpack")]);
        assert_eq!(chosen("C:\\a\0b\0c\0\0"), [PathBuf::from("C:\\a\\b"), PathBuf::from("C:\\a\\c")]);
        assert!(chosen("\0\0").is_empty());
    }
}
