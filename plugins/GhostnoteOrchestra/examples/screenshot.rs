//! Draws the plugin's window into PNG files without a host.
//!
//! `cargo run --release -p ghostnote-orchestra --example screenshot -- <output folder> [scale] [all]`
//!
//! With `all`, one of every instrument.

use std::path::Path;
use std::sync::Arc;

use ghostnote_kit::edits::{Edits, HandlerSlot};
use ghostnote_orchestra::ABOUT;
use ghostnote_orchestra::dsp::model::{Family, MODELS, index_of};
use ghostnote_orchestra::params::P;
use ghostnote_kit::params::Values;
use ghostnote_kit::presets::Preset;
use ghostnote_kit::shared::Shared;
use ghostnote_kit::ui::Editor;
use ghostnote_kit::ui::paint::Fonts;

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(dir) = args.next() else {
        eprintln!("usage: screenshot <output folder> [scale] [all]");
        std::process::exit(2);
    };
    let scale: f32 = args.next().and_then(|s| s.parse().ok()).unwrap_or(1.0);
    std::fs::create_dir_all(&dir).expect("the output folder can be created");
    let mut shots: Vec<(&str, bool)> = if args.next().is_some_and(|a| a == "all") {
        MODELS.iter().map(|m| (m.name, false)).collect()
    } else {
        ["Solo Violin", "Tutti"].map(|name| (name, false)).to_vec()
    };
    shots.push(("Tutti", true));
    for (name, menu) in shots {
        let shared = Arc::new(Shared::new(ABOUT.params, ABOUT.view));
        let model = index_of(name);
        let plays = |p: &&Preset| {
            let v = Values::new(ABOUT.params);
            p.apply(&v);
            v.choice(P::Instrument) == model
        };
        let sound = ABOUT.sounds().iter().find(|p| p.name == name).or_else(|| ABOUT.sounds().iter().find(plays));
        match sound {
            Some(preset) => preset.apply(&shared.values),
            None => shared.values.set_plain(P::Instrument, model as f32),
        }
        // A chord in the middle of its range; what is blown plays its root.
        let (low, high) = MODELS[model].range;
        let root = (low as usize + (high - low) as usize / 3 + 6) / 12 * 12;
        let mut view = vec![0.0; ABOUT.view];
        for step in if matches!(MODELS[model].family, Family::Woodwinds | Family::Brass) { &[2][..] } else { &[0, 7, 12, 16] } {
            view[root + step] = 1.0;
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
