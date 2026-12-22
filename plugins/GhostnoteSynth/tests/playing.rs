//! How the instrument behaves when it is played, through the same `Engine` the plugin runs.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use ghostnote_kit::params::Values;
use ghostnote_kit::{Controllers, Engine, Event, Note, Time};
use ghostnote_synth::ABOUT;
use ghostnote_synth::dsp::engine::{Synth, VIEW, view};
use ghostnote_synth::dsp::tables::TABLES;
use ghostnote_synth::params::{COUNT, FILTERS, P, SOURCES, TARGETS, WARPS, values};

/// Counts allocations made by the current thread while `COUNTING` is on.
struct Counter;

thread_local! {
    static COUNTING: Cell<bool> = const { Cell::new(false) };
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

fn count() {
    if COUNTING.try_with(Cell::get).unwrap_or(false) {
        let _ = ALLOCATIONS.try_with(|a| a.set(a.get() + 1));
    }
}

unsafe impl GlobalAlloc for Counter {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        count();
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static ALLOC: Counter = Counter;

const SR: f32 = 48_000.0;

fn set(changes: &[(P, f32)]) -> Values {
    let v = values();
    for (p, x) in changes {
        v.set_plain(*p, *x);
    }
    v
}

/// A parameter's choice by name.
fn pick(v: &Values, p: P, name: &str) {
    let i = p as usize;
    v.set(i, v.params()[i].from_choice(name).unwrap_or_else(|| panic!("no {name}")));
}

fn route(v: &Values, n: usize, source: &str, target: &str, amount: f32) {
    let first = P::Source1 as usize + n * 3;
    v.set_plain(first, SOURCES.iter().position(|s| *s == source).unwrap() as f32);
    v.set_plain(first + 1, TARGETS.iter().position(|s| *s == target).unwrap() as f32);
    v.set_plain(first + 2, amount);
}

fn on(at: f32, note: u8, velocity: f32) -> Event {
    Event { at: (at * SR) as usize, note: Note::On { note, velocity } }
}

fn off(at: f32, note: u8) -> Event {
    Event { at: (at * SR) as usize, note: Note::Off { note } }
}

struct Take {
    ctl: Controllers,
    tempo: f32,
    /// Where the song starts, if it runs.
    song: Option<f64>,
    block: usize,
}

const TAKE: Take = Take { ctl: Controllers { bend: 0.0, wheel: 0.0, pedal: false }, tempo: 120.0, song: None, block: 512 };

/// Plays `events` (sorted, times in the whole take) and looks at the view after every block.
fn play_with(e: &mut Synth, v: &Values, take: &Take, events: &[Event], secs: f32, mut look: impl FnMut(&[f32])) -> (Vec<f32>, Vec<f32>) {
    let n = (secs * SR) as usize;
    let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
    let mut shown = [0.0; VIEW];
    for a in (0..n).step_by(take.block) {
        let b = (a + take.block).min(n);
        let now: Vec<Event> = events.iter().filter(|e| (a..b).contains(&e.at)).map(|e| Event { at: e.at - a, note: e.note }).collect();
        let time = Time { tempo: take.tempo, beat: take.song.map(|s| s + a as f64 / SR as f64 * take.tempo as f64 / 60.0) };
        e.process(v, take.ctl, time, &now, &mut l[a..b], &mut r[a..b]);
        e.view(&mut shown);
        look(&shown);
    }
    (l, r)
}

fn play(v: &Values, events: &[Event], secs: f32) -> Vec<f32> {
    play_with(&mut Synth::new(SR), v, &TAKE, events, secs, |_| ()).0
}

fn secs(x: &[f32], from: f32, to: f32) -> &[f32] {
    &x[(from * SR) as usize..(to * SR) as usize]
}

fn rms(x: &[f32], from: f32, to: f32) -> f32 {
    let s = secs(x, from, to);
    (s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32).sqrt()
}

fn hz(note: f32) -> f32 {
    440.0 * 2f32.powf((note - 69.0) / 12.0)
}

/// Level of one frequency in `x`, over a Hann window.
fn tone(x: &[f32], f: f32) -> f32 {
    let (mut re, mut im) = (0.0f64, 0.0f64);
    for (i, s) in x.iter().enumerate() {
        let w = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / x.len() as f64).cos();
        let (sin, cos) = (std::f64::consts::TAU * f as f64 * i as f64 / SR as f64).sin_cos();
        re += *s as f64 * w * cos;
        im += *s as f64 * w * sin;
    }
    (4.0 / x.len() as f64 * (re * re + im * im).sqrt()) as f32
}

fn cents_off(x: &[f32], f: f32) -> f32 {
    let (mut lo, mut hi) = (f * 0.97, f * 1.03);
    for _ in 0..28 {
        let (a, b) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
        if tone(x, a) < tone(x, b) { lo = a } else { hi = b }
    }
    1200.0 * (0.5 * (lo + hi) / f).log2()
}

/// How bright a sound is: the share of its slope in its level.
fn edge(x: &[f32]) -> f32 {
    let slope: f32 = x.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum();
    (slope / x.iter().map(|x| x * x).sum::<f32>().max(1e-12)).sqrt()
}

#[test]
fn notes_are_in_tune_and_knobs_move_the_pitch() {
    for note in [24u8, 45, 69, 96] {
        let x = play(&values(), &[on(0.0, note, 0.8)], 1.0);
        let c = cents_off(secs(&x, 0.1, 0.95), hz(note as f32));
        assert!(c.abs() < 2.0, "note {note} is {c:.1} cents off");
    }
    let hears = |v: &Values, ctl: Controllers, note: f32| {
        let (x, _) = play_with(&mut Synth::new(SR), v, &Take { ctl, ..TAKE }, &[on(0.0, 57, 0.8)], 1.0, |_| ());
        let c = cents_off(secs(&x, 0.1, 0.95), hz(note));
        assert!(c.abs() < 2.0, "{c:.1} cents from {note}");
    };
    hears(&set(&[(P::AOctave, 1.0), (P::ASemi, -5.0), (P::AFine, 50.0)]), TAKE.ctl, 64.5);
    hears(&set(&[(P::Tune, -100.0)]), TAKE.ctl, 56.0);
    hears(&set(&[(P::BendRange, 12.0)]), Controllers { bend: 2.0, ..TAKE.ctl }, 69.0);
    hears(&set(&[(P::ALevel, 0.0), (P::SubLevel, 1.0), (P::SubOctave, 2.0)]), TAKE.ctl, 33.0);
    let v = set(&[(P::Macro1, 1.0)]);
    route(&v, 0, "Macro 1", "Pitch", 50.0);
    hears(&v, TAKE.ctl, 69.0);
}

#[test]
fn every_table_warp_filter_and_distortion_sounds_different() {
    let with = |p: P, n: usize, more: &[(P, f32)]| {
        let v = set(&[(P::APosition, 0.6), (P::BPosition, 0.3)]);
        more.iter().for_each(|(p, x)| v.set_plain(*p, *x));
        v.set_plain(p, n as f32);
        play(&v, &[on(0.0, 40, 0.9)], 0.3)
    };
    let filter = [(P::Cutoff, 700.0), (P::Resonance, 0.4)];
    for (p, count, more) in [
        (P::ATable, TABLES.len(), &[][..]),
        (P::AWarp, WARPS.len(), &[(P::AWarpAmount, 0.6)]),
        (P::Filter, FILTERS.len(), &filter),
        (P::DistMode, 4, &[(P::DistMix, 1.0)]),
    ] {
        let all: Vec<_> = (0..count).map(|i| with(p, i, more)).collect();
        for (i, a) in all.iter().enumerate() {
            let level = 20.0 * rms(a, 0.05, 0.3).log10();
            assert!((-50.0..-6.0).contains(&level), "{p:?} {i} is at {level:.1} dB");
            for (j, b) in all[..i].iter().enumerate() {
                let apart: Vec<f32> = a.iter().zip(b).map(|(a, b)| a - b).collect();
                assert!(rms(&apart, 0.05, 0.3) > 0.05 * rms(a, 0.05, 0.3), "{p:?} {i} and {j} are the same");
            }
        }
    }
}

#[test]
fn high_notes_are_clean() {
    // What lies between the overtones has folded back from above half the sample rate.
    let v = set(&[(P::APosition, 2.0 / 3.0)]);
    let x = play(&v, &[on(0.0, 100, 0.8)], 0.6);
    let x = secs(&x, 0.1, 0.55);
    let f = hz(100.0);
    let noise = (1..60).map(|i| f * 0.137 * i as f32).filter(|g| ((g / f).fract() - 0.5).abs() < 0.4).map(|g| tone(x, g)).fold(0.0, f32::max);
    assert!(noise < 0.002 * tone(x, f), "{} dB", 20.0 * (noise / tone(x, f)).log10());
}

#[test]
fn the_envelope_shapes_notes_and_they_end() {
    let v = set(&[(P::AmpAttack, 200.0), (P::AmpDecay, 200.0), (P::AmpSustain, 0.3), (P::AmpRelease, 100.0)]);
    let mut e = Synth::new(SR);
    let mut voices = Vec::new();
    let (x, _) = play_with(&mut e, &v, &TAKE, &[on(0.0, 57, 1.0), off(0.8, 57)], 1.5, |s| voices.push(s[view::VOICES]));
    let (early, top, held, after) = (rms(&x, 0.0, 0.05), rms(&x, 0.18, 0.23), rms(&x, 0.6, 0.8), rms(&x, 1.1, 1.5));
    assert!(early < 0.3 * top && (0.2..0.4).contains(&(held / top)) && after < 1e-4, "{early} {top} {held} {after}");
    assert!(voices.contains(&1.0) && *voices.last().unwrap() == 0.0);
}

#[test]
fn the_wobble_keeps_time_with_the_song_and_without_one() {
    // One wobble in each quarter, loud in the middle of it; the second step stays closed.
    let v = set(&[(P::Cutoff, 24.0), (P::Resonance, 0.0)]);
    for (p, c) in [(P::Count1, "1"), (P::Count2, "Hold"), (P::Count3, "2")] {
        pick(&v, p, c);
    }
    v.set_plain(P::Peak2, 0.0);
    v.set_plain(P::APosition, 0.66);
    route(&v, 0, "Wobble", "Cutoff", 80.0);
    for song in [None, Some(16.0)] {
        let mut lanes = Vec::new();
        let (x, _) = play_with(&mut Synth::new(SR), &v, &Take { song, block: 480, ..TAKE }, &[on(0.0, 40, 0.9)], 1.5, |s| lanes.push(s[view::LANE]));
        let level = |at: f32| rms(&x, at - 0.02, at + 0.02);
        assert!(level(0.25) > 4.0 * level(0.02) && level(0.25) > 4.0 * level(0.75), "{song:?}");
        assert!(level(1.125) > 4.0 * level(1.25) && level(1.375) > 4.0 * level(1.25), "{song:?}");
        assert!((lanes[149] - 3.0).abs() < 0.02, "{}", lanes[149]);
    }
    // Half a bar into the song the lane is at its third step.
    play_with(&mut Synth::new(SR), &v, &Take { song: Some(18.0), block: 16, ..TAKE }, &[on(0.0, 40, 0.9)], 0.001, |s| assert!((s[view::LANE] - 2.0).abs() < 0.01));
}

#[test]
fn every_source_moves_something_and_every_target_is_moved() {
    let ev = [on(0.0, 45, 0.6)];
    let base = [
        (P::ATable, 1.0), (P::BTable, 5.0), (P::BLevel, 0.4), (P::AWarp, 2.0), (P::BWarp, 1.0), (P::Cutoff, 900.0), (P::Drive, 0.1),
        (P::DistMix, 0.7), (P::APosition, 0.4), (P::BPosition, 0.4), (P::ALevel, 0.5), (P::ModSustain, 0.5),
        (P::Macro1, 0.7), (P::Macro2, 0.7), (P::Macro3, 0.7), (P::Macro4, 0.7),
    ];
    let take = Take { ctl: Controllers { wheel: 0.8, ..TAKE.ctl }, ..TAKE };
    let run = |v: &Values| play_with(&mut Synth::new(SR), v, &take, &ev, 0.4, |_| ()).0;
    let plain = run(&set(&base));
    let apart = |x: &[f32]| x.iter().zip(&plain).map(|(a, b)| (a - b).powi(2)).sum::<f32>().sqrt();
    for target in &TARGETS[1..] {
        let v = set(&base);
        route(&v, 0, "Macro 1", target, 60.0);
        assert!(apart(&run(&v)) > 0.1, "{target} doesn't move");
    }
    for source in &SOURCES[1..] {
        let v = set(&base);
        route(&v, 7, source, "Cutoff", 60.0);
        assert!(apart(&run(&v)) > 0.1, "{source} moves nothing");
    }
}

#[test]
fn mono_and_legato_play_one_note_and_go_back_to_held_keys() {
    for mode in [1.0, 2.0] {
        let v = set(&[(P::Mode, mode), (P::Glide, 40.0)]);
        let mut most = 0.0f32;
        let ev = [on(0.0, 57, 0.8), on(0.6, 64, 0.8), off(1.2, 64)];
        let (x, _) = play_with(&mut Synth::new(SR), &v, &TAKE, &ev, 1.9, |s| most = most.max(s[view::VOICES]));
        for (from, to, note) in [(0.1, 0.58, 57.0), (0.7, 1.18, 64.0), (1.35, 1.88, 57.0)] {
            assert!(cents_off(secs(&x, from, to), hz(note)).abs() < 5.0, "mode {mode}: not on {note} at {from}");
        }
        assert_eq!(most, 1.0);
    }
}

#[test]
fn the_pedal_holds_notes_and_repeated_notes_are_not_cut() {
    let v = values();
    let mut e = Synth::new(SR);
    let down = Take { ctl: Controllers { pedal: true, ..TAKE.ctl }, ..TAKE };
    let (x, _) = play_with(&mut e, &v, &down, &[on(0.0, 57, 0.7), off(0.1, 57)], 0.6, |_| ());
    assert!(rms(&x, 0.4, 0.6) > 1e-2, "the pedal did not hold the note");
    let (x, _) = play_with(&mut e, &v, &TAKE, &[], 0.6, |_| ());
    assert!(rms(&x, 0.4, 0.6) < 1e-4, "lifting the pedal did not release it");
    // Hosts may send the end of a note on the same sample as the next one, before it.
    let x = play(&v, &[on(0.0, 45, 0.8), off(0.5, 45), on(0.5, 45, 0.8)], 1.0);
    assert!(rms(&x, 0.8, 1.0) > 1e-2);
}

#[test]
fn many_notes_steal_quietly() {
    let v = set(&[(P::AmpRelease, 2000.0), (P::ALevel, 0.3)]);
    let ev: Vec<Event> = (0..40).flat_map(|i| [on(i as f32 * 0.05, 40 + i, 0.6)]).collect();
    let mut most = 0.0f32;
    let (x, _) = play_with(&mut Synth::new(SR), &v, &TAKE, &ev, 2.2, |s| most = most.max(s[view::VOICES]));
    assert!((10.0..=14.0).contains(&most), "{most} voices");
    let jump = x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    assert!(jump < 0.25, "clicks: {jump}");
}

#[test]
fn the_arpeggiator_plays_held_chords_in_time() {
    let v = set(&[(P::ArpMode, 1.0), (P::ArpGate, 0.4), (P::AmpRelease, 10.0)]);
    pick(&v, P::ArpRate, "1/8");
    let ev = [on(0.0, 57, 0.8), on(0.0, 60, 0.8), on(0.0, 64, 0.8), off(1.4, 57), off(1.4, 60), off(1.4, 64)];
    let (x, _) = play_with(&mut Synth::new(SR), &v, &Take { song: Some(4.0), ..TAKE }, &ev, 2.0, |_| ());
    for (i, note) in [57.0, 60.0, 64.0, 57.0].into_iter().enumerate() {
        let at = i as f32 * 0.25;
        assert!(cents_off(secs(&x, at + 0.005, at + 0.1), hz(note)).abs() < 20.0, "note {i}");
        assert!(rms(&x, at + 0.18, at + 0.24) < 1e-3, "no gap after note {i}");
    }
    assert!(rms(&x, 1.6, 2.0) < 1e-4, "it goes on after the keys are up");
}

#[test]
fn resonance_noise_and_width_do_what_they_say() {
    let saw = [(P::APosition, 0.66), (P::Cutoff, 1500.0)];
    let bright = |reso: f32| {
        let v = set(&saw);
        v.set_plain(P::Resonance, reso);
        edge(secs(&play(&v, &[on(0.0, 40, 0.8)], 0.5), 0.1, 0.5))
    };
    assert!(bright(0.95) > 1.3 * bright(0.0));
    let sides = |more: &[(P, f32)]| {
        let v = set(more);
        let (l, r) = play_with(&mut Synth::new(SR), &v, &TAKE, &[on(0.0, 45, 0.8)], 0.5, |_| ());
        let sum = |f: fn(f32, f32) -> f32| l.iter().zip(&r).map(|(l, r)| f(*l, *r).powi(2)).sum::<f32>();
        sum(|l, r| l - r) / sum(|l, r| l + r)
    };
    assert!(sides(&[]) < 1e-9, "a plain note is in the middle");
    let wide = [(P::AVoices, 7.0), (P::ASpread, 1.0), (P::ADetune, 0.4)];
    assert!(sides(&wide) > 0.1 && sides(&[wide[0], wide[1], wide[2], (P::Width, 0.0)]) < 1e-9);
    // The sub stays in the middle whatever happens to the rest.
    assert!(sides(&[(P::ALevel, 0.0), (P::SubLevel, 0.8), (P::Width, 1.0)]) < 1e-9);
}

#[test]
fn renders_the_same_every_time_whatever_the_block_size() {
    let v = values();
    ABOUT.sounds()[0].apply(&v);
    let ev = [on(0.0, 40, 0.9), on(0.0, 47, 0.9), off(0.3, 40), off(0.3, 47), on(0.31, 43, 0.5)];
    let run = |block: usize| play_with(&mut Synth::new(SR), &v, &Take { song: Some(0.0), block, ..TAKE }, &ev, 0.8, |_| ());
    let a = run(512);
    assert_eq!(a, run(512));
    let c = run(441);
    let (x, y) = (rms(&a.0, 0.0, 0.8), rms(&c.0, 0.0, 0.8));
    assert!((x / y - 1.0).abs() < 0.03, "{x} vs {y}");
}

#[test]
fn presets_are_about_as_loud_as_each_other_and_never_clip() {
    std::thread::scope(|s| {
        for p in ABOUT.sounds() {
            s.spawn(move || {
                let v = values();
                p.apply(&v);
                let beat = 60.0 / ABOUT.bpm;
                let mut ev: Vec<Event> = Vec::new();
                for (t, len, velocity, notes) in (ABOUT.phrase)(&p.group, &p.name, &v) {
                    ev.extend(notes.iter().flat_map(|n| [on(t * beat, *n, velocity), off((t + len) * beat, *n)]));
                }
                ev.sort_by_key(|e| e.at);
                let long = ABOUT.beats * beat;
                let take = Take { tempo: ABOUT.bpm, song: Some(0.0), ..TAKE };
                let (l, r) = play_with(&mut Synth::new(SR), &v, &take, &ev, long, |_| ());
                let peak = l.iter().chain(&r).fold(0.0f32, |m, x| m.max(x.abs()));
                assert!(peak < 0.93, "{} peaks at {peak}", p.name);
                let level = 20.0 * (0.5 * (rms(&l, 0.0, long).powi(2) + rms(&r, 0.0, long).powi(2))).sqrt().log10();
                assert!((-24.0..-11.0).contains(&level), "{} is at {level:.1} dB", p.name);
            });
        }
    });
}

#[test]
fn survives_anything_without_allocating() {
    // Random settings, notes and sample rates; the audio thread may never allocate or blow up.
    std::thread::scope(|s| {
        for seed in 1..=8u32 {
            s.spawn(move || {
                let mut x = seed.wrapping_mul(0x9e37_79b9);
                let mut next = move || {
                    x ^= x << 13;
                    x ^= x >> 17;
                    x ^= x << 5;
                    x
                };
                let sr = [22_050.0, 44_100.0, 48_000.0, 96_000.0, 192_000.0][seed as usize % 5];
                let v = values();
                let mut e = Synth::new(sr);
                let (mut l, mut r) = (vec![0.0f32; 700], vec![0.0f32; 700]);
                let mut shown = vec![0.0; VIEW];
                let mut events = Vec::with_capacity(32);
                for round in 0..400 {
                    if round % 5 == 0 {
                        for i in 0..COUNT {
                            if next() % 4 == 0 {
                                v.set(i, (next() % 1001) as f32 / 1000.0);
                            }
                        }
                    }
                    let n = 1 + next() as usize % l.len();
                    events.clear();
                    for _ in 0..next() % 8 {
                        let note = (next() % 128) as u8;
                        let kind = match next() % 9 {
                            0 => Note::AllOff,
                            1..=3 => Note::Off { note },
                            _ => Note::On { note, velocity: (next() % 128) as f32 / 127.0 },
                        };
                        events.push(Event { at: next() as usize % n, note: kind });
                    }
                    events.sort_by_key(|e| e.at);
                    let ctl = Controllers { bend: (next() % 5) as f32 - 2.0, wheel: (next() % 2) as f32, pedal: next() % 3 == 0 };
                    let beat = [None, Some((next() % 5000) as f64 * 0.013 - 4.0)][next() as usize % 2];
                    COUNTING.set(true);
                    e.process(&v, ctl, Time { tempo: 30.0 + (next() % 300) as f32, beat }, &events, &mut l[..n], &mut r[..n]);
                    e.view(&mut shown);
                    COUNTING.set(false);
                    let ok = l[..n].iter().chain(&r[..n]).all(|x| x.is_finite() && x.abs() <= 1.0) && shown.iter().all(|x| x.is_finite());
                    assert!(ok, "seed {seed} round {round}: bad output");
                }
                // The sound recovers from all of it.
                let calm = values();
                e.process(&calm, Controllers::default(), Time::at_tempo(120.0), &[Event { at: 0, note: Note::AllOff }], &mut l, &mut r);
                for _ in 0..(sr as usize * 20 / l.len()) {
                    e.process(&calm, Controllers::default(), Time::at_tempo(120.0), &[], &mut l, &mut r);
                }
                let left = l.iter().fold(0.0f32, |m, x| m.max(x.abs()));
                assert!(left < 1e-3, "seed {seed}: still {left}");
                assert_eq!(ALLOCATIONS.get(), 0, "seed {seed}: allocated while processing");
            });
        }
    });
}
