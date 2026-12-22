//! Draws the plugin's window into PNG files without a host.
//!
//! `cargo run --release -p ghostnote-synth --example screenshot -- <output folder> [scale]`

use std::path::Path;
use std::sync::Arc;

use ghostnote_kit::edits::Edits;
use ghostnote_kit::shared::Shared;
use ghostnote_kit::ui::Editor;
use ghostnote_kit::ui::paint::Fonts;
use ghostnote_synth::ABOUT;
use ghostnote_synth::dsp::engine::view;

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(dir) = args.next() else {
        eprintln!("usage: screenshot <output folder> [scale]");
        std::process::exit(2);
    };
    let scale: f32 = args.next().and_then(|s| s.parse().ok()).unwrap_or(1.0);
    std::fs::create_dir_all(&dir).expect("the output folder can be created");
    let shared = Arc::new(Shared::new(ABOUT.params, ABOUT.view));
    ABOUT.sounds()[0].apply(&shared.values);
    let mut now = vec![0.0; ABOUT.view];
    for (i, v) in [(view::A, 0.2), (view::B, 0.72), (view::CUTOFF, 0.62), (view::LANE, 3.4), (view::WOBBLE, 0.7), (view::LFO1, 0.3), (view::LFO2, 0.6), (view::AMP_ENV, 1.0), (view::MOD_ENV, 0.4), (view::VOICES, 1.0), (view::KEYS + 2, 16.0)] {
        now[i] = v;
    }
    shared.show(&now);
    shared.meter[0].set(0.6);
    shared.meter[1].set(0.5);
    let mut editor = Editor::new(&ABOUT, Edits { shared, handler: Default::default() }, Fonts::embedded(), None);
    for (page, x) in [("window", 80.0), ("routes", 380.0), ("effects", 640.0), ("voice", 900.0), ("list", 380.0), ("presets", 80.0)] {
        editor.mouse_down(x, 396.0);
        editor.mouse_up();
        if page == "window" {
            // The mouse is on another tab.
            editor.mouse_move(380.0, 396.0, false);
        }
        if page == "presets" {
            editor.mouse_down(520.0, 24.0);
            editor.mouse_up();
            editor.mouse_move(540.0, 130.0, false);
        }
        if page == "list" {
            editor.mouse_down(265.0, 72.0);
            editor.mouse_up();
            editor.mouse_move(262.0, 200.0, false);
        }
        editor.tick();
        let started = std::time::Instant::now();
        editor.render(scale).expect("a picture");
        let first = started.elapsed();
        let started = std::time::Instant::now();
        let pm = editor.render(scale).expect("a picture");
        let again = started.elapsed();
        pm.save_png(Path::new(&dir).join(format!("{page}.png"))).expect("the picture can be saved");
        println!("{page} (first {first:.1?}, then {again:.1?})");
    }
}
