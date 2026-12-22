//! The browser demo: the plugin's own sound and window behind the functions that every plugin's
//! demo exports. `site/src/demo` calls them; CONTRIBUTING.md describes them.
//!
//! The page loads the module twice: once in the audio thread (`audio_*`) and once for the window
//! (`window_*`). The two only share what the page passes between them.
//!
//! Every handle comes from `audio_new` or `window_new` and lives as long as the page.

// The page is the only caller and passes back the handles it was given.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::sync::{Arc, OnceLock};

use crate::dsp::engine::{Controllers, Engine, Event, Note, StringView};
use crate::edits::Edits;
use crate::params::{COUNT, P, Values};
use crate::phrases::{BEATS, BPM, phrase};
use crate::presets::PRESETS;
use crate::shared::Shared;
use crate::ui::paint::Fonts;
use crate::ui::picker::{Button, Id};
use crate::ui::{Changed, Editor, HEIGHT, WIDTH};

const BLOCK: usize = 1024;
/// What the window shows of the sound: level, fret and held of six strings, then two meters.
const VIEW: usize = 6 * 3 + 2;

// ---- the audio thread -------------------------------------------------------------------------

pub struct Audio {
    engine: Engine,
    values: Values,
    events: Vec<Event>,
    left: [f32; BLOCK],
    right: [f32; BLOCK],
    view: [f32; VIEW],
}

#[unsafe(no_mangle)]
extern "C" fn audio_new(sample_rate: f32) -> *mut Audio {
    Box::into_raw(Box::new(Audio {
        engine: Engine::new(sample_rate),
        values: Values::default(),
        events: Vec::with_capacity(64),
        left: [0.0; BLOCK],
        right: [0.0; BLOCK],
        view: [0.0; VIEW],
    }))
}

fn audio(a: *mut Audio) -> &'static mut Audio {
    // SAFETY: see the module's notes; the audio thread makes one call at a time.
    unsafe { &mut *a }
}

#[unsafe(no_mangle)]
extern "C" fn audio_left(a: *mut Audio) -> *const f32 {
    audio(a).left.as_ptr()
}

#[unsafe(no_mangle)]
extern "C" fn audio_right(a: *mut Audio) -> *const f32 {
    audio(a).right.as_ptr()
}

#[unsafe(no_mangle)]
extern "C" fn audio_param(a: *mut Audio, id: usize, value: f32) {
    if id < COUNT {
        audio(a).values.set(id, value);
    }
}

/// Plays a note in the next block, or lets it go when `velocity` is 0.
#[unsafe(no_mangle)]
extern "C" fn audio_note(a: *mut Audio, note: u32, velocity: f32) {
    let note = note.min(127) as u8;
    let note = if velocity > 0.0 { Note::On { note, velocity } } else { Note::Off { note } };
    audio(a).events.push(Event { at: 0, note });
}

#[unsafe(no_mangle)]
extern "C" fn audio_silence(a: *mut Audio) {
    audio(a).events.push(Event { at: 0, note: Note::AllOff });
}

#[unsafe(no_mangle)]
extern "C" fn audio_process(a: *mut Audio, frames: usize) {
    let a = audio(a);
    let (l, r) = (&mut a.left[..frames.min(BLOCK)], &mut a.right[..frames.min(BLOCK)]);
    a.engine.process(&a.values, Controllers::default(), BPM, &a.events, l, r);
    a.events.clear();
    for (slot, s) in a.view.chunks_exact_mut(3).zip(a.engine.strings()) {
        slot.copy_from_slice(&[s.level, s.fret.map_or(-1.0, |f| f as f32), s.held as u8 as f32]);
    }
    for (slot, side) in a.view[VIEW - 2..].iter_mut().zip([&*l, &*r]) {
        let fall = (-(side.len() as f32) / 12_000.0).exp();
        *slot = side.iter().fold(*slot * fall, |m, x| m.max(x.abs()));
    }
}

#[unsafe(no_mangle)]
extern "C" fn audio_view(a: *mut Audio) -> *const f32 {
    audio(a).view.as_ptr()
}

#[unsafe(no_mangle)]
extern "C" fn view_len() -> usize {
    VIEW
}

#[unsafe(no_mangle)]
extern "C" fn param_count() -> usize {
    COUNT
}

// ---- the window -------------------------------------------------------------------------------

pub struct Window {
    shared: Arc<Shared>,
    editor: Editor,
    params: [f32; COUNT],
    view: [f32; VIEW],
    phrase: Vec<f32>,
    /// Text going to the page or coming from it.
    text: Vec<u8>,
    asked: Button,
}

#[unsafe(no_mangle)]
extern "C" fn window_new() -> *mut Window {
    let shared = Arc::new(Shared::new());
    PRESETS[0].apply(&shared.values);
    let editor = Editor::new(Edits { shared: Arc::clone(&shared), handler: Arc::default() }, Fonts::embedded(), None);
    Box::into_raw(Box::new(Window { shared, editor, params: [0.0; COUNT], view: [0.0; VIEW], phrase: Vec::new(), text: Vec::new(), asked: Button::Save }))
}

fn window(w: *mut Window) -> &'static mut Window {
    // SAFETY: see the module's notes; the page's main thread makes one call at a time.
    unsafe { &mut *w }
}

#[unsafe(no_mangle)]
extern "C" fn window_width() -> f32 {
    WIDTH
}

#[unsafe(no_mangle)]
extern "C" fn window_height() -> f32 {
    HEIGHT
}

/// Where the page writes what `audio_view` showed.
#[unsafe(no_mangle)]
extern "C" fn window_view(w: *mut Window) -> *mut f32 {
    window(w).view.as_mut_ptr()
}

/// Advances the animation. Returns whether the window has to be drawn again.
#[unsafe(no_mangle)]
extern "C" fn window_tick(w: *mut Window) -> bool {
    let w = window(w);
    let v = &w.view;
    w.shared.show_strings(&std::array::from_fn(|i| StringView {
        level: v[i * 3],
        fret: (v[i * 3 + 1] >= 0.0 && v[i * 3] > 0.0).then_some(v[i * 3 + 1] as i32),
        held: v[i * 3 + 2] > 0.0,
    }));
    w.shared.meter[0].set(v[VIEW - 2]);
    w.shared.meter[1].set(v[VIEW - 1]);
    w.editor.tick() != Changed::Nothing
}

/// Draws the window and returns its pixels: RGBA, `width * scale` by `height * scale`, rounded.
#[unsafe(no_mangle)]
extern "C" fn window_render(w: *mut Window, scale: f32) -> *const u8 {
    window(w).editor.render(scale).map_or(std::ptr::null(), |pm| pm.data().as_ptr())
}

#[unsafe(no_mangle)]
extern "C" fn window_down(w: *mut Window, x: f32, y: f32, double: bool) {
    let e = &mut window(w).editor;
    if double { e.double_click(x, y) } else { e.mouse_down(x, y) }
}

#[unsafe(no_mangle)]
extern "C" fn window_move(w: *mut Window, x: f32, y: f32, fine: bool) {
    window(w).editor.mouse_move(x, y, fine);
}

#[unsafe(no_mangle)]
extern "C" fn window_up(w: *mut Window) {
    window(w).editor.mouse_up();
}

#[unsafe(no_mangle)]
extern "C" fn window_leave(w: *mut Window) {
    window(w).editor.mouse_leave();
}

/// Scrolls the open preset picker. Returns false, for the page to scroll, if it isn't open.
#[unsafe(no_mangle)]
extern "C" fn window_wheel(w: *mut Window, x: f32, y: f32, notches: f32) -> bool {
    let e = &mut window(w).editor;
    e.menu_open() && e.wheel(x, y, notches, false)
}

/// What a button in the window asks the page for: 0 nothing, 1 a name to save the sound under, 2 a
/// file to install, 3 a name to share a pack under. The proposed name is in `window_text`.
#[unsafe(no_mangle)]
extern "C" fn window_request(w: *mut Window) -> i32 {
    let w = window(w);
    let Some(button) = w.editor.take_request() else { return 0 };
    w.asked = button;
    w.text = w.editor.proposal(button).into_bytes();
    match button {
        Button::Save => 1,
        Button::Install => 2,
        Button::Share(_) => 3,
        Button::Folder => 0,
    }
}

#[unsafe(no_mangle)]
extern "C" fn window_text(w: *mut Window) -> *const u8 {
    window(w).text.as_ptr()
}

#[unsafe(no_mangle)]
extern "C" fn window_text_len(w: *mut Window) -> usize {
    window(w).text.len()
}

/// Makes room for `len` bytes of text from the page.
#[unsafe(no_mangle)]
extern "C" fn window_text_new(w: *mut Window, len: usize) -> *mut u8 {
    let w = window(w);
    w.text = vec![0; len.min(ghostnote_presets::MAX_BYTES + 1)];
    w.text.as_mut_ptr()
}

/// Takes the name in the text and leaves the file there. A saved sound also appears in the window.
#[unsafe(no_mangle)]
extern "C" fn window_save(w: *mut Window) {
    let w = window(w);
    let name = String::from_utf8_lossy(&w.text).into_owned();
    let file = w.editor.file(w.asked, &name).unwrap_or_default();
    if w.asked == Button::Save {
        w.editor.install(Some(&file));
    }
    w.text = file.into_bytes();
}

/// Installs the file in the text.
#[unsafe(no_mangle)]
extern "C" fn window_install(w: *mut Window) {
    let w = window(w);
    let text = std::mem::take(&mut w.text);
    w.editor.install(std::str::from_utf8(&text).ok());
}

/// The current values, `param_count` of them. The page sends the ones that changed to the sound.
#[unsafe(no_mangle)]
extern "C" fn window_params(w: *mut Window) -> *const f32 {
    let w = window(w);
    for (i, p) in w.params.iter_mut().enumerate() {
        *p = w.shared.values.get(i);
    }
    w.params.as_ptr()
}

/// The presets as JSON: `[{"name", "group"}]`, `presets_len` bytes.
#[unsafe(no_mangle)]
extern "C" fn presets() -> *const u8 {
    preset_list().as_ptr()
}

#[unsafe(no_mangle)]
extern "C" fn presets_len() -> usize {
    preset_list().len()
}

fn preset_list() -> &'static str {
    static LIST: OnceLock<String> = OnceLock::new();
    LIST.get_or_init(|| {
        let list: Vec<_> = PRESETS.iter().map(|p| format!(r#"{{"name":"{}","group":"{}"}}"#, p.name, p.group)).collect();
        format!("[{}]", list.join(","))
    })
}

#[unsafe(no_mangle)]
extern "C" fn window_load(w: *mut Window, preset: usize) {
    window(w).editor.load(Id { pack: 0, nth: preset });
}

/// The preset that is loaded and unchanged, or -1.
#[unsafe(no_mangle)]
extern "C" fn window_preset(w: *mut Window) -> i32 {
    PRESETS.iter().position(|p| p.matches(&window(w).shared.values)).map_or(-1, |i| i as i32)
}

/// The next note played in the window: the note number, plus 256 when it starts. -1 for none.
#[unsafe(no_mangle)]
extern "C" fn window_note(w: *mut Window) -> i32 {
    match window(w).shared.from_window.pop() {
        Some(Note::On { note, .. }) => note as i32 + 256,
        Some(Note::Off { note }) => note as i32,
        _ => -1,
    }
}

/// Something to play with the current sound: `phrase_len` numbers, four for each note: start and
/// length in seconds, note, velocity.
#[unsafe(no_mangle)]
extern "C" fn window_phrase(w: *mut Window) -> *const f32 {
    let w = window(w);
    let values = &w.shared.values;
    let (group, name) = match PRESETS.iter().find(|p| p.matches(values)) {
        Some(p) => (p.group.as_str(), p.name.as_str()),
        // An edited sound: what its guitar would play.
        None => (PRESETS.iter().find(|p| p.guitar() == values.choice(P::Guitar)).map_or("", |p| &p.group), ""),
    };
    let beat = 60.0 / BPM;
    w.phrase.clear();
    for (at, len, velocity, notes) in phrase(group, name) {
        for n in notes {
            w.phrase.extend([at * beat, len * beat, n as f32, velocity]);
        }
    }
    w.phrase.as_ptr()
}

#[unsafe(no_mangle)]
extern "C" fn window_phrase_len(w: *mut Window) -> usize {
    window(w).phrase.len()
}

/// Length of the phrase in seconds, to loop it.
#[unsafe(no_mangle)]
extern "C" fn phrase_seconds() -> f32 {
    BEATS * 60.0 / BPM
}
