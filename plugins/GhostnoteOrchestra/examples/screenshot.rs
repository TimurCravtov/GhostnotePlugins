//! Draws the plugin's window into PNG files without a host.
//!
//! `cargo run --release -p ghostnote-orchestra --example screenshot -- <output folder> [scale]`

use std::path::Path;
use std::sync::Arc;

use ghostnote_kit::edits::{Edits, HandlerSlot};
use ghostnote_orchestra::ABOUT;
use ghostnote_kit::shared::Shared;
use ghostnote_kit::ui::Editor;
use ghostnote_kit::ui::paint::Fonts;

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(dir) = args.next() else {
        eprintln!("usage: screenshot <output folder> [scale]");
        std::process::exit(2);
    };
    let scale: f32 = args.next().and_then(|s| s.parse().ok()).unwrap_or(1.0);
    std::fs::create_dir_all(&dir).expect("the output folder can be created");
    let mut shots: Vec<(&str, bool)> = Vec::new();
    for name in ["Tutti", "Timpani"] {
        shots.push((name, false));
    }
    shots.push(("Tutti", true));
    for (name, menu) in shots {
        let shared = Arc::new(Shared::new(ABOUT.params, ABOUT.view));
        ABOUT.sounds().iter().find(|p| p.name == name).expect("a preset").apply(&shared.values);
        // A C major chord sounding.
        let mut view = vec![0.0; ABOUT.view];
        for key in [48, 52, 55, 60] {
            view[key] = 1.0;
        }
        shared.show(&view);
        shared.meter[0].set(0.3);
        shared.meter[1].set(0.22);
        let fonts = Fonts::embedded();
        let mut editor = Editor::new(&ABOUT, Edits { shared, handler: Arc::<HandlerSlot>::default() }, fonts, None);
        if menu {
            editor.mouse_down(520.0, 24.0);
            editor.mouse_up();
            editor.mouse_move(540.0, 130.0, false);
        }
        editor.tick();
        let started = std::time::Instant::now();
        editor.render(scale).expect("a picture");
        let first = started.elapsed();
        let started = std::time::Instant::now();
        let pm = editor.render(scale).expect("a picture");
        let again = started.elapsed();
        let file = Path::new(&dir).join(if menu { "Presets.png".to_string() } else { format!("{name}.png") });
        pm.save_png(&file).expect("the picture can be saved");
        println!("{} (first {first:.1?}, then {again:.1?})", file.display());
    }
}
