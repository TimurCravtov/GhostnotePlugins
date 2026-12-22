//! The synthesizer: voices with two oscillators, a sub, noise and a filter, what moves them, and the
//! effects behind them.

use std::f32::consts::TAU;

use ghostnote_kit::dsp::fx::{Chorus, Delay, Reverb};
use ghostnote_kit::dsp::util::{FlushTiny, OnePole, Oversampler, Rng, db, lerp, lerp_log, midi_hz, pole, soft};
use ghostnote_kit::params::Values;
use ghostnote_kit::{Controllers, Event, Note, Time};

use super::arp::{self, Arp};
use super::effects::{Distortion, Squash};
use super::filter::Filter;
use super::motion;
use super::tables::{Table, Waves, tables};
use crate::params::{COUNTS, P, RATES, ROUTES, SOURCES, STEPS, TARGETS};

/// What the window shows, see [`view`].
pub const VIEW: usize = view::KEYS + 8;
pub mod view {
    /// Where the needles are, 0 to 1.
    pub const A: usize = 0;
    pub const B: usize = 1;
    /// The filter's frequency on the knob's scale.
    pub const CUTOFF: usize = 2;
    /// Where the wobble lane is, in steps, and how far open.
    pub const LANE: usize = 3;
    pub const WOBBLE: usize = 4;
    /// Where the LFOs are in their cycle.
    pub const LFO1: usize = 5;
    pub const LFO2: usize = 6;
    pub const AMP_ENV: usize = 7;
    pub const MOD_ENV: usize = 8;
    /// How many notes sound.
    pub const VOICES: usize = 9;
    /// Notes that are held, 16 in each number.
    pub const KEYS: usize = 10;
}

/// Samples between two looks at what moves the sound. Everything is blended in between.
const CHUNK: usize = 16;
/// Notes that sound at once.
const VOICES: usize = 10;
/// With room for stolen notes to fade out.
const SLOTS: usize = 14;
const UNISON: usize = 9;
/// Keys remembered when only one note plays at a time.
const STACK: usize = 32;
/// Most notes the arpeggiator starts and ends in one chunk.
const BURST: usize = 96;

type Block = [f32; CHUNK];

/// Knobs that glide to where they are turned to. Those of B are three after those of A.
#[allow(dead_code)]
#[derive(Clone, Copy)]
#[repr(usize)]
enum K {
    APosition,
    AWarp,
    ALevel,
    BPosition,
    BWarp,
    BLevel,
    Sub,
    Noise,
    Color,
    Cutoff,
    Resonance,
    Drive,
    Macro1,
    Macro2,
    Macro3,
    Macro4,
    DistDrive,
    DistMix,
    Squash,
    Chorus,
    Width,
    DelayMix,
    DelayFeedback,
    ReverbMix,
    ReverbSize,
    Volume,
}

/// In the order of [`K`].
const KNOBS: [P; 26] = [
    P::APosition,
    P::AWarpAmount,
    P::ALevel,
    P::BPosition,
    P::BWarpAmount,
    P::BLevel,
    P::SubLevel,
    P::NoiseLevel,
    P::NoiseColor,
    P::Cutoff,
    P::Resonance,
    P::Drive,
    P::Macro1,
    P::Macro2,
    P::Macro3,
    P::Macro4,
    P::DistDrive,
    P::DistMix,
    P::Squash,
    P::Chorus,
    P::Width,
    P::DelayMix,
    P::DelayFeedback,
    P::ReverbMix,
    P::ReverbSize,
    P::Volume,
];

/// Positions in `params::WARPS`.
mod warp {
    pub const SYNC: usize = 1;
    pub const BEND: usize = 2;
    pub const PINCH: usize = 3;
    pub const MIRROR: usize = 4;
    pub const FM: usize = 5;
    pub const RING: usize = 6;
    pub const GRIT: usize = 7;
}

/// Positions in `params::TARGETS`. Those of oscillator B come four after those of A.
mod target {
    pub const PITCH: usize = 1;
    pub const A_POSITION: usize = 2;
    pub const A_WARP: usize = 3;
    pub const A_PITCH: usize = 4;
    pub const A_LEVEL: usize = 5;
    pub const B_PITCH: usize = 8;
    pub const CUTOFF: usize = 10;
    pub const RESONANCE: usize = 11;
    pub const DRIVE: usize = 12;
    pub const NOISE: usize = 13;
    pub const VOLUME: usize = 14;
    pub const PAN: usize = 15;
    pub const DISTORTION: usize = 16;
}

/// Positions in the choices of the play mode.
const MONO: usize = 1;
const LEGATO: usize = 2;

#[derive(Clone, Copy)]
struct Adsr {
    /// In seconds.
    attack: f32,
    decay: f32,
    sustain: f32,
    release: f32,
}

#[derive(Clone, Copy)]
struct OscSettings {
    table: usize,
    warp: usize,
    /// Semitones away from the note.
    pitch: f32,
    voices: usize,
    /// In semitones to each side.
    detune: f32,
    spread: f32,
}

#[derive(Clone, Copy)]
struct Lfo {
    shape: usize,
    /// Beats in a cycle.
    rate: f32,
    /// 0 starts with the note, 1 goes on by itself, 2 stops after a cycle.
    mode: usize,
}

struct Settings {
    knobs: [f32; KNOBS.len()],
    osc: [OscSettings; 2],
    sub_shape: usize,
    sub_pitch: f32,
    filter: usize,
    key_track: f32,
    /// Whether anything can turn up the filter's drive.
    driven: bool,
    wobble: usize,
    step: f32,
    counts: [f32; 8],
    peaks: [f32; 8],
    amp: Adsr,
    modulation: Adsr,
    lfos: [Lfo; 2],
    /// Source, target, amount.
    routes: [(usize, usize, f32); ROUTES],
    dist_mode: usize,
    delay_beats: f32,
    arp: arp::Settings,
    mode: usize,
    /// In seconds.
    glide: f32,
    bend_range: f32,
    tune: f32,
}

impl Settings {
    fn read(v: &Values) -> Self {
        let osc = |first: P| {
            let p = |p: P| first as usize + p as usize - P::ATable as usize;
            OscSettings {
                table: v.choice(p(P::ATable)),
                warp: v.choice(p(P::AWarp)),
                pitch: v.plain(p(P::AOctave)) * 12.0 + v.plain(p(P::ASemi)) + v.plain(p(P::AFine)) / 100.0,
                voices: (v.plain(p(P::AVoices)) as usize).clamp(1, UNISON),
                detune: v.plain(p(P::ADetune)).powf(1.5),
                spread: v.plain(p(P::ASpread)),
            }
        };
        let adsr = |first: P| {
            let p = |i: usize| v.plain(first as usize + i);
            Adsr { attack: p(0) / 1000.0, decay: p(1) / 1000.0, sustain: p(2), release: p(3) / 1000.0 }
        };
        let lfo = |first: P| {
            let p = |i: usize| v.choice(first as usize + i);
            Lfo { shape: p(0), rate: RATES[p(1)].1, mode: p(2) }
        };
        let routes = std::array::from_fn(|i| {
            let first = P::Source1 as usize + i * 3;
            let (source, target, amount) = (v.choice(first), v.choice(first + 1), v.plain(first + 2) / 100.0);
            // Half way is an octave and all the way four, so that a little is right for vibrato.
            let pitch = [target::PITCH, target::A_PITCH, target::B_PITCH].contains(&target);
            (source, target, if pitch { 48.0 * amount * amount.abs() } else { amount })
        });
        Self {
            knobs: KNOBS.map(|p| v.get(p as usize)),
            osc: [osc(P::ATable), osc(P::BTable)],
            sub_shape: v.choice(P::SubShape),
            sub_pitch: -12.0 * v.choice(P::SubOctave) as f32,
            filter: v.choice(P::Filter),
            key_track: v.plain(P::KeyTrack),
            driven: v.plain(P::Drive) > 0.0 || routes.iter().any(|r| r.0 != 0 && r.1 == target::DRIVE && r.2 != 0.0),
            wobble: v.choice(P::WobbleShape),
            step: STEPS[v.choice(P::WobbleStep)].1,
            counts: std::array::from_fn(|i| COUNTS[v.choice(P::Count1 as usize + i)].1),
            peaks: std::array::from_fn(|i| v.plain(P::Peak1 as usize + i)),
            amp: adsr(P::AmpAttack),
            modulation: adsr(P::ModAttack),
            lfos: [lfo(P::Lfo1Shape), lfo(P::Lfo2Shape)],
            routes,
            dist_mode: v.choice(P::DistMode),
            delay_beats: RATES[v.choice(P::DelayTime)].1,
            arp: arp::Settings {
                mode: v.choice(P::ArpMode),
                rate: RATES[v.choice(P::ArpRate)].1,
                octaves: (v.plain(P::ArpOctaves) as usize).max(1),
                gate: v.plain(P::ArpGate),
                swing: v.plain(P::ArpSwing),
            },
            mode: v.choice(P::Mode),
            glide: v.plain(P::Glide) / 1000.0,
            bend_range: v.plain(P::BendRange),
            tune: v.plain(P::Tune) / 100.0,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Attack,
    Decay,
    Release,
}

#[derive(Clone, Copy)]
struct Envelope {
    level: f32,
    stage: Stage,
}

impl Envelope {
    fn advance(&mut self, s: &Adsr, dt: f32) -> f32 {
        // A decay or release is as long as it takes to come down by 40 dB.
        let fall = |time: f32| (-4.6 * dt / time.max(1e-4)).exp();
        match self.stage {
            Stage::Attack => {
                self.level += dt / s.attack.max(1e-4);
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => self.level = s.sustain + (self.level - s.sustain) * fall(s.decay),
            Stage::Release => self.level *= fall(s.release),
        }
        self.level
    }
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Idle,
    Held,
    Released,
    /// Makes room for another note, within a few milliseconds.
    Stolen,
}

#[derive(Clone, Copy, Default)]
struct OscState {
    phases: [f32; UNISON],
    /// Of the plain wave that bends the other oscillator.
    other: f32,
    /// Where these were at the end of the last chunk.
    position: f32,
    warp: f32,
    level: f32,
}

struct Voice {
    state: State,
    note: u8,
    velocity: f32,
    /// Higher for later notes.
    born: u64,
    /// Nothing to blend from yet.
    fresh: bool,
    pitch: f32,
    target: f32,
    /// Semitones per second.
    slope: f32,
    /// Since the note began.
    beats: f64,
    chance: f32,
    amp: Envelope,
    modulation: Envelope,
    osc: [OscState; 2],
    sub: f32,
    rng: Rng,
    dark: [OnePole; 2],
    over: [Oversampler; 2],
    filter: Filter,
    fade: f32,
    gain: [f32; 2],
    sub_gain: f32,
}

/// What all voices have in common during a chunk.
struct Context<'a> {
    set: &'a Settings,
    /// The knobs on their way, by [`K`].
    knobs: &'a [f32; KNOBS.len()],
    tables: &'static [Table],
    sr: f32,
    n: usize,
    /// Beats in this chunk, and where the song or the clock is.
    beats: f64,
    clock: f64,
    wobble: f32,
    wheel: f32,
    /// Semitones everything is off by: pitch bend and tuning.
    bend: f32,
}

/// Where a voice's sound goes. The sub skips the filter and the distortion, so that it stays clean.
struct Bus {
    main: [Block; 2],
    sub: Block,
}

impl Voice {
    fn new(sr: f32, seed: u32) -> Self {
        let rest = Envelope { level: 0.0, stage: Stage::Release };
        Self {
            state: State::Idle,
            note: 0,
            velocity: 0.0,
            born: 0,
            fresh: true,
            pitch: 60.0,
            target: 60.0,
            slope: 0.0,
            beats: 0.0,
            chance: 0.0,
            amp: rest,
            modulation: rest,
            osc: Default::default(),
            sub: 0.0,
            rng: Rng::new(seed),
            dark: [OnePole::default(); 2],
            over: [Oversampler::new(), Oversampler::new()],
            filter: Filter::new(sr),
            fade: 1.0,
            gain: [0.0; 2],
            sub_gain: 0.0,
        }
    }

    fn start(&mut self, note: u8, velocity: f32, from: Option<f32>, glide: f32, born: u64) {
        self.state = State::Held;
        self.fresh = true;
        self.pitch = from.unwrap_or(note as f32);
        self.amp.level = 0.0;
        self.modulation.level = 0.0;
        for osc in &mut self.osc {
            *osc = OscState::default();
            // The first one starts at the beginning, which makes basses even; the rest anywhere.
            for phase in &mut osc.phases[1..] {
                *phase = self.rng.unit().min(0.999);
            }
        }
        self.sub = 0.0;
        self.dark = Default::default();
        self.filter.clear();
        self.fade = 1.0;
        self.gain = [0.0; 2];
        self.sub_gain = 0.0;
        self.go_to(note, velocity, glide, born);
        self.strike();
    }

    /// Moves on to another note without a break.
    fn go_to(&mut self, note: u8, velocity: f32, glide: f32, born: u64) {
        (self.note, self.velocity, self.born) = (note, velocity, born);
        self.target = note as f32;
        self.slope = (self.target - self.pitch) / glide.max(1e-3);
        if glide <= 0.0 {
            self.pitch = self.target;
        }
    }

    /// Starts the envelopes, from where they are, and the LFOs.
    fn strike(&mut self) {
        self.amp.stage = Stage::Attack;
        self.modulation.stage = Stage::Attack;
        self.beats = 0.0;
        self.chance = self.rng.bipolar();
    }

    fn release(&mut self) {
        if self.state == State::Held {
            self.state = State::Released;
            self.amp.stage = Stage::Release;
            self.modulation.stage = Stage::Release;
        }
    }

    /// Where an LFO is in its cycle, and in which cycle.
    fn cycle(&self, lfo: &Lfo, clock: f64) -> (f32, u32) {
        let at = if lfo.mode == 1 { clock } else { self.beats } / lfo.rate as f64;
        // Every note gets other random values, but the same whenever the song is played.
        let seed = if lfo.mode == 1 { 0 } else { self.born as u32 * 64 };
        if lfo.mode == 2 && at >= 1.0 {
            return (0.9999, seed);
        }
        ((at - at.floor()).min(0.9999) as f32, seed.wrapping_add(at.floor() as i64 as u32))
    }

    /// Adds the voice to `bus`. Returns how much the distortion is moved, and tells `shown`.
    fn run(&mut self, ctx: &Context, bus: &mut Bus, shown: &mut [f32; view::KEYS]) -> f32 {
        let (set, n, dt) = (ctx.set, ctx.n, ctx.n as f32 / ctx.sr);
        if self.pitch != self.target {
            self.pitch += self.slope * dt;
            if (self.target - self.pitch) * self.slope <= 0.0 {
                self.pitch = self.target;
            }
        }
        let amp = self.amp.advance(&set.amp, dt);
        let modulation = self.modulation.advance(&set.modulation, dt);
        let cycles = [0, 1].map(|i| self.cycle(&set.lfos[i], ctx.clock));
        let lfo = [0, 1].map(|i| motion::lfo(set.lfos[i].shape, cycles[i].0, cycles[i].1));
        self.beats += ctx.beats;

        let macros = K::Macro1 as usize;
        let sources: [f32; SOURCES.len()] = [
            0.0,
            ctx.wobble,
            lfo[0],
            lfo[1],
            modulation,
            amp,
            self.velocity,
            ((self.pitch - 60.0) / 48.0).clamp(-1.0, 1.0),
            ctx.wheel,
            self.chance,
            ctx.knobs[macros],
            ctx.knobs[macros + 1],
            ctx.knobs[macros + 2],
            ctx.knobs[macros + 3],
        ];
        let mut moved = [0.0; TARGETS.len()];
        for (source, target, amount) in set.routes {
            moved[target] += sources[source] * amount;
        }
        let pitch = self.pitch + ctx.bend + moved[target::PITCH];

        let mut sound = [[0.0; CHUNK]; 2];
        let mut positions = [0.0; 2];
        for (o, position) in positions.iter_mut().enumerate() {
            *position = (ctx.knobs[K::APosition as usize + o * 3] + moved[target::A_POSITION + o * 4]).clamp(0.0, 1.0);
        }
        for o in 0..2 {
            let now = OscState {
                position: positions[o],
                warp: (ctx.knobs[K::AWarp as usize + o * 3] + moved[target::A_WARP + o * 4]).clamp(0.0, 1.0),
                level: (ctx.knobs[K::ALevel as usize + o * 3] + moved[target::A_LEVEL + o * 4]).clamp(0.0, 1.0).powf(1.5),
                ..self.osc[o]
            };
            if self.fresh {
                self.osc[o] = now;
            }
            if now.level > 0.0 || self.osc[o].level > 0.0 {
                // FM and ring modulation use the plain wave of the other oscillator.
                let mut other = [0.0; CHUNK];
                if [warp::FM, warp::RING].contains(&set.osc[o].warp) {
                    let theirs = &set.osc[1 - o];
                    let step = step(pitch + theirs.pitch + moved[target::A_PITCH + (1 - o) * 4], ctx.sr);
                    let waves = ctx.tables[theirs.table].waves(positions[1 - o], step);
                    for x in &mut other[..n] {
                        *x = waves.at(self.osc[o].other);
                        self.osc[o].other = (self.osc[o].other + step).fract();
                    }
                }
                let step = step(pitch + set.osc[o].pitch + moved[target::A_PITCH + o * 4], ctx.sr);
                self.osc[o].run(&set.osc[o], &ctx.tables[set.osc[o].table], &now, step, n, &other, &mut sound);
            }
            (self.osc[o].position, self.osc[o].warp, self.osc[o].level) = (now.position, now.warp, now.level);
        }

        let noise = (ctx.knobs[K::Noise as usize] + moved[target::NOISE]).clamp(0.0, 1.0);
        if noise > 0.0 {
            let a = pole(lerp_log(250.0, 20_000.0, ctx.knobs[K::Color as usize]), ctx.sr);
            // Dark noise is as loud as bright noise.
            let level = noise * noise * 0.6 * ((2.0 - a) / a).sqrt().min(8.0);
            for (dark, side) in self.dark.iter_mut().zip(&mut sound) {
                dark.a = a;
                for x in &mut side[..n] {
                    *x += level * dark.low(self.rng.bipolar());
                }
            }
        }

        if set.driven {
            let drive = (ctx.knobs[K::Drive as usize] + moved[target::DRIVE]).clamp(0.0, 1.0);
            let (gain, level) = (db(drive * 30.0), db(drive * -17.0));
            for (over, side) in self.over.iter_mut().zip(&mut sound) {
                for x in &mut side[..n] {
                    *x = over.run(*x * gain, soft) * level;
                }
            }
        }

        let track = set.key_track * (self.pitch - 60.0) / 12.0 / OCTAVES;
        let cutoff = (ctx.knobs[K::Cutoff as usize] + moved[target::CUTOFF] + track).clamp(0.0, 1.0);
        if set.filter != 0 {
            let resonance = (ctx.knobs[K::Resonance as usize] + moved[target::RESONANCE]).clamp(0.0, 1.0);
            self.filter.set(set.filter, lerp_log(20.0, 20_000.0, cutoff), resonance);
            for (i, side) in sound.iter_mut().enumerate() {
                for x in &mut side[..n] {
                    *x = self.filter.run(i, *x);
                }
            }
        }

        if self.state == State::Stolen {
            self.fade = (self.fade - dt / 0.004).max(0.0);
        }
        let gain = amp * self.fade * lerp(0.35, 1.0, self.velocity) * (1.0 + moved[target::VOLUME]).clamp(0.0, 2.0);
        let pan = moved[target::PAN].clamp(-1.0, 1.0);
        for (i, side) in sound.iter().enumerate() {
            let now = gain * (1.0 + if i == 0 { -pan } else { pan }).min(1.0);
            let (was, by) = (self.gain[i], (now - self.gain[i]) / n as f32);
            for (k, (out, x)) in bus.main[i][..n].iter_mut().zip(side).enumerate() {
                *out += x * (was + by * k as f32);
            }
            self.gain[i] = now;
        }

        let level = gain * ctx.knobs[K::Sub as usize].powf(1.5);
        if level > 0.0 || self.sub_gain > 0.0 {
            let step = step(pitch + set.sub_pitch, ctx.sr);
            // The square is the last wave of the first table.
            let square = ctx.tables[0].waves(1.0, step);
            let (was, by) = (self.sub_gain, (level - self.sub_gain) / n as f32);
            for (k, out) in bus.sub[..n].iter_mut().enumerate() {
                let x = self.sub;
                let y = match set.sub_shape {
                    0 => 0.6 * (TAU * x).sin(),
                    1 => 0.73 * (1.0 - 4.0 * ((x + 0.25).fract() - 0.5).abs()),
                    _ => square.at(x),
                };
                *out += y * (was + by * k as f32);
                self.sub = (x + step).fract();
            }
        }
        self.sub_gain = level;

        self.fresh = false;
        if (self.state == State::Released && amp < 1e-4) || self.fade <= 0.0 {
            self.state = State::Idle;
        }
        shown[view::A] = positions[0];
        shown[view::B] = positions[1];
        shown[view::CUTOFF] = cutoff;
        shown[view::LFO1] = cycles[0].0;
        shown[view::LFO2] = cycles[1].0;
        shown[view::AMP_ENV] = amp;
        shown[view::MOD_ENV] = modulation;
        moved[target::DISTORTION]
    }
}

/// Octaves from one end of the cutoff knob to the other.
const OCTAVES: f32 = 9.965_784;

/// How much of a cycle passes with every sample.
fn step(pitch: f32, sr: f32) -> f32 {
    (midi_hz(pitch) / sr).min(0.45)
}

impl OscState {
    /// Adds all unison voices to `out`, going from the state at the end of the last chunk to `now`.
    #[allow(clippy::too_many_arguments)]
    fn run(&mut self, set: &OscSettings, table: &Table, now: &Self, step: f32, n: usize, other: &Block, out: &mut [Block; 2]) {
        // How much faster than the note the wave is read, at most, which decides its overtones.
        let w = now.warp.max(self.warp);
        let stretch = match set.warp {
            warp::SYNC | warp::PINCH => 1.0 + 7.0 * w,
            warp::BEND => 0.5 / fold_point(w),
            warp::MIRROR => 1.0 + w,
            warp::FM => 1.0 + 3.0 * w,
            _ => 1.0,
        };
        let (w0, by) = (self.warp, (now.warp - self.warp) / n as f32);
        let grit = lerp_log(96.0, 3.0, now.warp);
        let mut mix = [[0.0; CHUNK]; 2];
        for u in 0..set.voices {
            let last = set.voices - 1;
            let off = if last == 0 { 0.0 } else { 2.0 * u as f32 / last as f32 - 1.0 };
            let step = (step * 2f32.powf(off * set.detune / 12.0)).min(0.45);
            // Neighbours go to opposite sides, so that neither side is the higher one.
            let pan = off * set.spread * if u.min(last - u) % 2 == 1 { -1.0 } else { 1.0 };
            let voice = Strand {
                from: table.waves(self.position, step * stretch),
                to: table.waves(now.position, step * stretch),
                moving: self.position != now.position,
                step,
                n,
                sides: [(0.5 * (1.0 - pan)).sqrt(), (0.5 * (1.0 + pan)).sqrt()],
            };
            let phase = &mut self.phases[u];
            let amount = |i: usize| w0 + by * i as f32;
            match set.warp {
                warp::SYNC => voice.run(phase, &mut mix, |v, i, x| {
                    let y = x * (1.0 + 7.0 * amount(i));
                    // The jump back at the end of the cycle is a quick blend, or it would hiss.
                    let edge = ((1.0 - x) / (0.04 * (amount(i) * 4.0).min(1.0)).max(2.0 * v.step)).min(1.0);
                    lerp(v.wave(i, 0.0), v.wave(i, wrap(y)), edge)
                }),
                warp::BEND => voice.run(phase, &mut mix, |v, i, x| {
                    let m = fold_point(amount(i));
                    v.wave(i, if x < m { 0.5 * x / m } else { 0.5 + 0.5 * (x - m) / (1.0 - m) })
                }),
                warp::PINCH => voice.run(phase, &mut mix, |v, i, x| {
                    v.wave(i, ((x - 0.5) * (1.0 + 7.0 * amount(i)) + 0.5).clamp(0.0, 1.0))
                }),
                warp::MIRROR => voice.run(phase, &mut mix, |v, i, x| lerp(v.wave(i, x), v.wave(i, 1.0 - (2.0 * x - 1.0).abs()), amount(i))),
                warp::FM => voice.run(phase, &mut mix, |v, i, x| v.wave(i, wrap(x + 1.2 * amount(i) * amount(i) * other[i]))),
                warp::RING => voice.run(phase, &mut mix, |v, i, x| v.wave(i, x) * lerp(1.0, 2.2 * other[i], amount(i))),
                warp::GRIT => voice.run(phase, &mut mix, |v, i, x| {
                    lerp(v.wave(i, x), v.wave(i, (x * grit).floor() / grit), (amount(i) * 6.0).min(1.0))
                }),
                _ => voice.run(phase, &mut mix, |v, i, x| v.wave(i, x)),
            }
        }
        let norm = 1.0 / (set.voices as f32).sqrt();
        let (was, by) = (self.level * norm, (now.level - self.level) * norm / n as f32);
        for (out, mix) in out.iter_mut().zip(&mix) {
            for (i, (out, x)) in out[..n].iter_mut().zip(mix).enumerate() {
                *out += x * (was + by * i as f32);
            }
        }
    }
}

/// Where a bent wave is at its middle.
fn fold_point(warp: f32) -> f32 {
    0.5 - 0.46 * warp
}

/// The part after the point, also of numbers a little below zero.
#[inline(always)]
fn wrap(x: f32) -> f32 {
    let x = x + 8.0;
    x - x as i32 as f32
}

/// One unison voice during a chunk.
struct Strand<'a> {
    from: Waves<'a>,
    to: Waves<'a>,
    moving: bool,
    step: f32,
    n: usize,
    sides: [f32; 2],
}

impl Strand<'_> {
    #[inline(always)]
    fn wave(&self, i: usize, x: f32) -> f32 {
        let to = self.to.at(x);
        if self.moving { lerp(self.from.at(x), to, i as f32 / self.n as f32) } else { to }
    }

    #[inline(always)]
    fn run(&self, phase: &mut f32, out: &mut [Block; 2], f: impl Fn(&Self, usize, f32) -> f32) {
        let mut x = *phase;
        let [left, right] = out;
        for i in 0..self.n {
            let y = f(self, i, x);
            left[i] += y * self.sides[0];
            right[i] += y * self.sides[1];
            x += self.step;
            if x >= 1.0 {
                x -= 1.0;
            }
        }
        *phase = x;
    }
}

pub struct Synth {
    sr: f32,
    tables: &'static [Table],
    voices: Vec<Voice>,
    /// Notes started so far.
    born: u64,
    knobs: [f32; KNOBS.len()],
    /// The play mode, and whether the arpeggiator is on.
    playing: (usize, bool),
    arp: Arp,
    /// Keys down when one note plays at a time, oldest first.
    keys: [(u8, f32); STACK],
    key_count: usize,
    /// The pitch to glide from.
    last: Option<f32>,
    /// Keys that only the pedal holds, a bit for each.
    pedalled: u128,
    pedal: bool,
    /// Beats since the first note, or in the song.
    clock: f64,
    constant: [OnePole; 2],
    distortion: Distortion,
    dist_drive: f32,
    squash: Squash,
    chorus: Chorus,
    delay: Delay,
    reverb: Reverb,
    shown: [f32; view::KEYS],
    /// Samples since a note last sounded, to stop working when nothing is left to hear.
    quiet: usize,
}

impl Synth {
    pub fn new(sr: f32) -> Self {
        let sr = sr.clamp(8000.0, 384_000.0);
        Self {
            sr,
            tables: tables(),
            voices: (0..SLOTS).map(|i| Voice::new(sr, 7919 * (i as u32 + 1))).collect(),
            born: 0,
            knobs: [0.0; KNOBS.len()],
            playing: (0, false),
            arp: Arp::new(),
            keys: [(0, 0.0); STACK],
            key_count: 0,
            last: None,
            pedalled: 0,
            pedal: false,
            clock: 0.0,
            constant: [OnePole::new(12.0, sr); 2],
            distortion: Distortion::new(sr),
            dist_drive: 0.0,
            squash: Squash::new(sr),
            chorus: Chorus::new(sr),
            delay: Delay::new(sr),
            reverb: Reverb::new(sr),
            shown: [0.0; view::KEYS],
            quiet: usize::MAX,
        }
    }

    /// A key goes down or up.
    fn key(&mut self, note: Note, set: &Settings) {
        match note {
            Note::Off { note } if self.pedal => {
                self.pedalled |= 1 << note.min(127);
                return;
            }
            Note::On { note, .. } => {
                if self.arp.held().next().is_none() {
                    // Without a song, everything that keeps time starts with the first key.
                    self.clock = 0.0;
                }
                self.pedalled &= !(1 << note.min(127));
            }
            Note::Off { .. } => {}
            Note::AllOff => self.pedalled = 0,
        }
        // It also knows the keys while it's off, for the window and for when it is switched on.
        self.arp.hold(note);
        if set.arp.mode == 0 || note == Note::AllOff {
            self.play(note, set);
        }
    }

    fn play(&mut self, note: Note, set: &Settings) {
        match note {
            Note::On { note, velocity } => {
                let velocity = velocity.clamp(0.02, 1.0);
                if set.mode == 0 {
                    self.voices.iter_mut().filter(|v| v.note == note).for_each(Voice::release);
                    self.start(note, velocity, set, set.glide > 0.0);
                    return;
                }
                self.forget(note);
                if self.key_count == STACK {
                    self.keys.copy_within(1.., 0);
                    self.key_count -= 1;
                }
                self.keys[self.key_count] = (note, velocity);
                self.key_count += 1;
                self.born += 1;
                let born = self.born;
                if let Some(v) = self.voices.iter_mut().find(|v| v.state == State::Held) {
                    v.go_to(note, velocity, set.glide, born);
                    if set.mode == MONO {
                        v.strike();
                    }
                    self.last = Some(note as f32);
                } else {
                    // What still rings makes way.
                    self.voices.iter_mut().filter(|v| v.state == State::Released).for_each(|v| v.state = State::Stolen);
                    self.start(note, velocity, set, set.mode != LEGATO);
                }
            }
            Note::Off { note } => {
                let top = self.key_count > 0 && self.keys[self.key_count - 1].0 == note;
                self.forget(note);
                if set.mode != 0 && self.key_count > 0 {
                    if top {
                        // Back to the key that is still down.
                        let (back, velocity) = self.keys[self.key_count - 1];
                        if let Some(v) = self.voices.iter_mut().find(|v| v.state == State::Held) {
                            v.go_to(back, velocity, set.glide, v.born);
                            self.last = Some(back as f32);
                        }
                    }
                    return;
                }
                self.voices.iter_mut().filter(|v| v.note == note).for_each(Voice::release);
            }
            Note::AllOff => {
                self.key_count = 0;
                self.voices.iter_mut().for_each(Voice::release);
            }
        }
    }

    fn forget(&mut self, note: u8) {
        if let Some(i) = self.keys[..self.key_count].iter().position(|k| k.0 == note) {
            self.keys.copy_within(i + 1..self.key_count, i);
            self.key_count -= 1;
        }
    }

    fn start(&mut self, note: u8, velocity: f32, set: &Settings, glides: bool) {
        let sounding = |v: &Voice| [State::Held, State::Released].contains(&v.state);
        if self.voices.iter().filter(|v| sounding(v)).count() >= VOICES {
            // The quietest of those let go, or else the oldest, makes way.
            let released = self.voices.iter_mut().filter(|v| v.state == State::Released).min_by(|a, b| a.amp.level.total_cmp(&b.amp.level));
            if let Some(v) = released {
                v.state = State::Stolen;
            } else if let Some(v) = self.voices.iter_mut().filter(|v| v.state == State::Held).min_by_key(|v| v.born) {
                v.state = State::Stolen;
            }
        }
        let free = self.voices.iter().position(|v| v.state == State::Idle);
        let slot = free.or_else(|| (0..SLOTS).filter(|i| self.voices[*i].state == State::Stolen).min_by(|a, b| self.voices[*a].fade.total_cmp(&self.voices[*b].fade)));
        let Some(slot) = slot else { return };
        self.born += 1;
        let from = self.last.filter(|_| glides && set.glide > 0.0);
        self.voices[slot].start(note, velocity, from, set.glide, self.born);
        self.last = Some(note as f32);
    }

    /// Everything stops when the notes are to be played in another way.
    fn follow(&mut self, set: &Settings) {
        let playing = (set.mode, set.arp.mode != 0);
        if playing != self.playing {
            self.playing = playing;
            self.arp.silence(&mut |_| {});
            self.key_count = 0;
            self.voices.iter_mut().for_each(Voice::release);
        }
    }

    fn chunk(&mut self, n: usize, set: &Settings, ctl: Controllers, tempo: f32, beat: Option<f64>, l: &mut [f32], r: &mut [f32]) {
        let beats = n as f64 / self.sr as f64 * tempo as f64 / 60.0;
        if let Some(beat) = beat {
            self.clock = beat;
        }
        if set.arp.mode != 0 {
            let mut notes = [Note::AllOff; BURST];
            let mut count = 0;
            self.arp.advance(&set.arp, beats, beat, |note| {
                if count < BURST {
                    notes[count] = note;
                    count += 1;
                }
            });
            for note in &notes[..count] {
                self.play(*note, set);
            }
        }

        let busy = self.voices.iter().any(|v| v.state != State::Idle);
        // Knobs turned in silence are there at once.
        let glide = if self.quiet > self.sr as usize { 1.0 } else { 1.0 - (-(n as f32) / (0.006 * self.sr)).exp() };
        for (now, to) in self.knobs.iter_mut().zip(&set.knobs) {
            *now += glide * (to - *now);
            if (to - *now).abs() < 1e-5 {
                *now = *to;
            }
        }
        self.quiet = if busy { 0 } else { self.quiet.saturating_add(n) };

        let at = (self.clock / set.step as f64).rem_euclid(8.0).min(7.9999);
        let (i, f) = (at as usize, at.fract() as f32);
        let wobble = set.peaks[i] * if set.counts[i] == 0.0 { 1.0 } else { motion::wobble(set.wobble, (f * set.counts[i]).fract()) };
        self.shown[view::LANE] = at as f32;
        self.shown[view::WOBBLE] = wobble;

        // Long enough for the slowest echoes and the reverb to fade.
        if self.quiet > (self.sr * 30.0) as usize {
            self.clock += beats;
            return;
        }

        let ctx = Context {
            set,
            knobs: &self.knobs,
            tables: self.tables,
            sr: self.sr,
            n,
            beats,
            clock: self.clock,
            wobble,
            wheel: ctl.wheel,
            // The controllers come in as if the range were two semitones.
            bend: ctl.bend * 0.5 * set.bend_range + set.tune,
        };
        let mut bus = Bus { main: [[0.0; CHUNK]; 2], sub: [0.0; CHUNK] };
        let mut drive = 0.0;
        let latest = self.voices.iter().filter(|v| v.state != State::Idle).map(|v| v.born).max().unwrap_or(0);
        for v in self.voices.iter_mut().filter(|v| v.state != State::Idle) {
            // The window and the distortion, which all notes share, follow the latest note.
            if v.born == latest {
                drive = v.run(&ctx, &mut bus, &mut self.shown);
            } else {
                v.run(&ctx, &mut bus, &mut [0.0; view::KEYS]);
            }
        }
        self.clock += beats;

        for ((out, side), constant) in [&mut *l, &mut *r].into_iter().zip(&bus.main).zip(&mut self.constant) {
            for (out, x) in out.iter_mut().zip(side) {
                *out = constant.high(*x) * 0.8;
            }
        }
        let knob = |k: K| self.knobs[k as usize];
        self.dist_drive += 0.3 * ((knob(K::DistDrive) + drive).clamp(0.0, 1.0) - self.dist_drive);
        self.distortion.run(l, r, set.dist_mode, self.dist_drive, knob(K::DistMix));
        for ((l, r), sub) in l.iter_mut().zip(r.iter_mut()).zip(&bus.sub) {
            *l += sub * 0.6;
            *r += sub * 0.6;
        }
        self.squash.run(l, r, knob(K::Squash));
        self.chorus.run(l, r, knob(K::Chorus));
        let width = knob(K::Width) * 2.0;
        for (l, r) in l.iter_mut().zip(r.iter_mut()) {
            let (mid, side) = (0.5 * (*l + *r), 0.5 * (*l - *r) * width);
            (*l, *r) = (mid + side, mid - side);
        }
        let mut echo = 60.0 / tempo * set.delay_beats;
        while echo > Delay::MAX {
            // Too long to remember; half of it is still in time.
            echo *= 0.5;
        }
        self.delay.run(l, r, knob(K::DelayMix) * 0.8, echo, knob(K::DelayFeedback) * 0.92);
        self.reverb.run(l, r, knob(K::ReverbMix) * 0.7, knob(K::ReverbSize));
        let volume = db(lerp(-36.0, 12.0, knob(K::Volume))) * LEVEL;
        for x in l.iter_mut().chain(r.iter_mut()) {
            *x = ceiling(*x * volume);
        }
    }
}

/// Brings the sound to the level of the other plugins.
const LEVEL: f32 = 0.7;

impl ghostnote_kit::Engine for Synth {
    fn process(&mut self, values: &Values, ctl: Controllers, time: Time, events: &[Event], left: &mut [f32], right: &mut [f32]) {
        let _flush = FlushTiny::new();
        left.fill(0.0);
        right.fill(0.0);
        let frames = left.len().min(right.len());
        let set = Settings::read(values);
        self.follow(&set);
        if self.pedal && !ctl.pedal {
            self.pedal = false;
            for note in 0..128u8 {
                if self.pedalled >> note & 1 == 1 {
                    self.key(Note::Off { note }, &set);
                }
            }
            self.pedalled = 0;
        }
        self.pedal = ctl.pedal;
        let tempo = if time.tempo.is_finite() { time.tempo.clamp(20.0, 400.0) } else { 120.0 };
        let (mut at, mut next) = (0, 0);
        while at < frames {
            while next < events.len() && events[next].at <= at {
                self.key(events[next].note, &set);
                next += 1;
            }
            let end = events.get(next).map_or(frames, |e| e.at.min(frames));
            let n = (end - at).min(CHUNK);
            let beat = time.beat.filter(|b| b.is_finite()).map(|b| b + at as f64 / self.sr as f64 * tempo as f64 / 60.0);
            self.chunk(n, &set, ctl, tempo, beat, &mut left[at..at + n], &mut right[at..at + n]);
            at += n;
        }
    }

    fn view(&self, out: &mut [f32]) {
        if out.len() < VIEW {
            return;
        }
        out[..view::KEYS].copy_from_slice(&self.shown);
        out[view::VOICES] = self.voices.iter().filter(|v| v.state != State::Idle).count() as f32;
        let mut keys = [0u32; 8];
        for note in self.arp.held() {
            keys[note as usize >> 4 & 7] |= 1 << (note & 15);
        }
        for (out, k) in out[view::KEYS..].iter_mut().zip(keys) {
            *out = k as f32;
        }
    }
}

/// Leaves normal levels alone and rounds off anything that would clip.
#[inline]
fn ceiling(x: f32) -> f32 {
    const KNEE: f32 = 0.8;
    let a = x.abs();
    if a <= KNEE {
        return x;
    }
    (KNEE + (1.0 - KNEE) * soft((a - KNEE) / (1.0 - KNEE))).copysign(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_knobs_and_the_positions_of_choices_match() {
        assert_eq!(KNOBS[K::ALevel as usize], P::ALevel);
        assert_eq!(KNOBS[K::BPosition as usize], P::BPosition);
        assert_eq!(KNOBS[K::Cutoff as usize], P::Cutoff);
        assert_eq!(KNOBS[K::Macro1 as usize], P::Macro1);
        assert_eq!(KNOBS[K::Volume as usize], P::Volume);
        for (i, name) in [(target::B_PITCH, "B pitch"), (target::CUTOFF, "Cutoff"), (target::NOISE, "Noise"), (target::DISTORTION, "Distortion")] {
            assert_eq!(TARGETS[i], name);
        }
        assert_eq!((target::A_LEVEL + 4, TARGETS[target::A_LEVEL + 4]), (9, "B level"));
        for (i, name) in [(warp::SYNC, "Sync"), (warp::FM, "FM"), (warp::GRIT, "Grit")] {
            assert_eq!(crate::params::WARPS[i], name);
        }
        assert!((midi_hz(69.0) - 440.0).abs() < 1e-3 && (OCTAVES - 1000f32.log2()).abs() < 1e-3);
    }
}
