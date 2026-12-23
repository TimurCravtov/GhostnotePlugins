//! The editor as a view inside whatever window the host gives us: what Windows and macOS share.
//!
//! VST3 calls the view on the host's GUI thread, where its events arrive too, so nothing in here is
//! ever used by two threads.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::picker::Button;
use super::{Editor, HEIGHT, WIDTH};

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
mod macos_dialogs;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
mod windows_dialogs;

#[cfg(target_os = "macos")]
pub use macos::EditorView;
#[cfg(target_os = "macos")]
use macos_dialogs as dialogs;
#[cfg(windows)]
pub use windows::{EditorView, unregister};
#[cfg(windows)]
use windows_dialogs as dialogs;

/// The smallest window in which everything can still be read, as a part of the full size.
const SMALLEST: f32 = 0.6;

struct Content {
    editor: Editor,
    /// The whole view as both systems want it: BGRA, the top row first.
    pixels: Vec<u32>,
    /// Size of the view in pixels.
    size: (i32, i32),
    #[cfg(target_os = "macos")]
    pace: macos::Pace,
}

type SharedContent = Rc<RefCell<Content>>;

fn scaled(scale: f32) -> (i32, i32) {
    ((WIDTH * scale).round() as i32, (HEIGHT * scale).round() as i32)
}

impl Content {
    fn new(editor: Editor, size: (i32, i32)) -> SharedContent {
        Rc::new(RefCell::new(Self {
            editor,
            pixels: Vec::new(),
            size,
            #[cfg(target_os = "macos")]
            pace: Default::default(),
        }))
    }

    /// Scale and top left corner of the picture inside the view.
    fn fit(&self) -> (f32, i32, i32) {
        let (w, h) = self.size;
        let scale = (w as f32 / WIDTH).min(h as f32 / HEIGHT).max(0.1);
        let (pw, ph) = scaled(scale);
        (scale, (w - pw) / 2, (h - ph) / 2)
    }

    fn to_units(&self, x: i32, y: i32) -> (f32, f32) {
        let (scale, ox, oy) = self.fit();
        ((x - ox) as f32 / scale, (y - oy) as f32 / scale)
    }

    /// Draws the editor in the middle of `pixels`. Returns whether there is something to show.
    fn compose(&mut self) -> bool {
        let (scale, ox, oy) = self.fit();
        let (w, h) = self.size;
        if w <= 0 || h <= 0 {
            return false;
        }
        self.pixels.resize(w as usize * h as usize, 0);
        let Some(frame) = self.editor.render(scale) else { return false };
        let (fw, fh) = (frame.width() as i32, frame.height() as i32);
        if (fw, fh) != (w, h) {
            self.pixels.fill(0xff0f0f0f);
        }
        // Rounding can make the picture a pixel larger than a view of its shape.
        let (left, top) = (ox.max(0), oy.max(0));
        for y in 0..fh.min(h - top) {
            let src = &frame.pixels()[(y * fw) as usize..][..fw.min(w - left).max(0) as usize];
            let dst = &mut self.pixels[((y + top) * w + left) as usize..];
            for (d, s) in dst.iter_mut().zip(src) {
                *d = 0xff00_0000 | (s.red() as u32) << 16 | (s.green() as u32) << 8 | s.blue() as u32;
            }
        }
        true
    }

    /// Left, top, right and bottom, in pixels, of what changes on every frame.
    fn moving(&self) -> impl Iterator<Item = [i32; 4]> {
        let (scale, ox, oy) = self.fit();
        let px = move |v: f32, o: i32| (v * scale) as i32 + o;
        self.editor.motion_boxes().into_iter().map(move |[x, y, w, h]| [px(x, ox), px(y, oy), px(x + w, ox) + 1, px(y + h, oy) + 1])
    }
}

/// Does what a button of the preset picker asked for. A dialog runs the host's event loop, so the
/// editor isn't borrowed while one is open.
fn answer(owner: dialogs::Owner, content: &SharedContent) {
    let Ok(mut c) = content.try_borrow_mut() else { return };
    let (Some(button), Some(folder)) = (c.editor.take_request(), c.editor.folder().map(|f| f.to_path_buf())) else { return };
    let name = c.editor.proposal(button);
    drop(c);
    // The dialogs can only start in a folder that exists.
    let _ = std::fs::create_dir_all(&folder);
    match button {
        Button::Folder => dialogs::show(owner, &folder),
        Button::Install => install(content, &dialogs::open(owner, &folder)),
        Button::Save | Button::Share(_) => {
            // A pack is shared to give it away, so it doesn't start among the player's own.
            let share = button != Button::Save;
            let start = if share { folder.ancestors().nth(3).unwrap_or(&folder) } else { &folder };
            let Some(path) = dialogs::save(owner, start, &name, share) else { return };
            if let Ok(mut c) = content.try_borrow_mut() {
                c.editor.save(button, &path);
            }
        }
    }
}

fn install(content: &SharedContent, files: &[PathBuf]) {
    for file in files {
        let text = ghostnote_presets::library::open(file).ok();
        if let Ok(mut c) = content.try_borrow_mut() {
            c.editor.install(text.as_deref());
        }
    }
}

/// The path a dialog returned, with the ending without which the plugin would never find the file
/// again. `None` if that is another file, which the dialog didn't ask about replacing.
fn with_ending(path: &Path, ending: &str) -> Option<PathBuf> {
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case(ending)) {
        return Some(path.to_path_buf());
    }
    let mut path = path.as_os_str().to_owned();
    path.push(".");
    path.push(ending);
    let path = PathBuf::from(path);
    (!path.exists()).then_some(path)
}
