//! Renders presets to WAV files without a host, to listen to them or measure them.
//!
//! `cargo run --release -p ghostnote-synth --example render -- <output folder> [preset name part]`

use std::path::Path;

use ghostnote_kit::presets::Preset;
use ghostnote_kit::{Controllers, Engine, Event, Note, Time};
use ghostnote_synth::dsp::engine::Synth;
use ghostnote_synth::{ABOUT, params};

const SR: f32 = 48_000.0;

fn render(p: &Preset) -> (Vec<f32>, Vec<f32>, f32) {
    let values = params::values();
    p.apply(&values);
    let beat = SR * 60.0 / ABOUT.bpm;
    let mut events: Vec<Event> = Vec::new();
    for (t, len, velocity, notes) in (ABOUT.phrase)(&p.group, &p.name, &values) {
        for note in notes {
            events.push(Event { at: (t * beat) as usize, note: Note::On { note, velocity } });
            events.push(Event { at: ((t + len) * beat) as usize, note: Note::Off { note } });
        }
    }
    events.sort_by_key(|e| e.at);
    let frames = ((ABOUT.beats + 4.0) * beat) as usize;
    let (mut l, mut r) = (vec![0.0; frames], vec![0.0; frames]);
    let mut engine = Synth::new(SR);
    let started = std::time::Instant::now();
    const BLOCK: usize = 512;
    for start in (0..frames).step_by(BLOCK) {
        let end = (start + BLOCK).min(frames);
        let block: Vec<Event> =
            events.iter().filter(|e| (start..end).contains(&e.at)).map(|e| Event { at: e.at - start, note: e.note }).collect();
        let time = Time { tempo: ABOUT.bpm, beat: Some(start as f64 / beat as f64) };
        engine.process(&values, Controllers::default(), time, &block, &mut l[start..end], &mut r[start..end]);
    }
    let load = started.elapsed().as_secs_f32() / (frames as f32 / SR);
    (l, r, load)
}

fn write_wav(path: &Path, l: &[f32], r: &[f32]) -> std::io::Result<()> {
    let data: Vec<u8> =
        l.iter().zip(r).flat_map(|(a, b)| [*a, *b]).flat_map(|x| ((x.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()).collect();
    let mut out = Vec::with_capacity(data.len() + 44);
    out.extend(b"RIFF");
    out.extend((36 + data.len() as u32).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend([1, 0, 2, 0]);
    out.extend((SR as u32).to_le_bytes());
    out.extend((SR as u32 * 4).to_le_bytes());
    out.extend([4, 0, 16, 0]);
    out.extend(b"data");
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
    std::fs::write(path, out)
}

fn main() -> std::io::Result<()> {
    let mut args = std::env::args().skip(1);
    let Some(dir) = args.next() else {
        eprintln!("usage: render <output folder> [preset name part]");
        std::process::exit(2);
    };
    let filter = args.next().unwrap_or_default().to_lowercase();
    std::fs::create_dir_all(&dir)?;
    for p in ABOUT.sounds().iter().filter(|p| p.name.to_lowercase().contains(&filter)) {
        let (l, r, load) = render(p);
        let peak = l.iter().chain(&r).fold(0.0f32, |m, x| m.max(x.abs()));
        // Without the tail.
        let sung = (ABOUT.beats * SR * 60.0 / ABOUT.bpm) as usize;
        let rms = (l[..sung].iter().chain(&r[..sung]).map(|x| x * x).sum::<f32>() / (sung * 2) as f32).sqrt();
        write_wav(&Path::new(&dir).join(format!("{}.wav", p.name)), &l, &r)?;
        println!(
            "{:<20} {:<8} peak {:6.1} dB   rms {:6.1} dB   {:4.1}% of one core",
            p.name,
            p.group,
            20.0 * peak.max(1e-6).log10(),
            20.0 * rms.max(1e-6).log10(),
            load * 100.0
        );
    }
    Ok(())
}
