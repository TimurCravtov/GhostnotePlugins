//! The plugin's parameters. Their order and names are saved in projects and preset files, so only add
//! new ones at the end and never rename any, see `ghostnote_kit::params`.

use ghostnote_kit::params::{Param, Range, Values, choice, names, pct};

use crate::dsp::tables::TABLES;

/// Lengths of notes, in beats.
pub const RATES: [(&str, f32); 14] = [
    ("8 bars", 32.0),
    ("4 bars", 16.0),
    ("2 bars", 8.0),
    ("1 bar", 4.0),
    ("1/2", 2.0),
    ("1/4 D", 1.5),
    ("1/4", 1.0),
    ("1/8 D", 0.75),
    ("1/4 T", 2.0 / 3.0),
    ("1/8", 0.5),
    ("1/8 T", 1.0 / 3.0),
    ("1/16", 0.25),
    ("1/16 T", 1.0 / 6.0),
    ("1/32", 0.125),
];
pub const STEPS: [(&str, f32); 4] = [("1/8 steps", 0.5), ("1/4 steps", 1.0), ("1/2 steps", 2.0), ("1 bar steps", 4.0)];
/// Wobbles in one step of the lane. `Hold` stays where the step's height is.
pub const COUNTS: [(&str, f32); 9] = [
    ("Hold", 0.0),
    ("1", 1.0),
    ("2", 2.0),
    ("3", 3.0),
    ("4", 4.0),
    ("5", 5.0),
    ("6", 6.0),
    ("8", 8.0),
    ("12", 12.0),
];

const TABLE_NAMES: [&str; TABLES.len()] = names(&TABLES);
const RATE_NAMES: [&str; RATES.len()] = names(&RATES);
const STEP_NAMES: [&str; STEPS.len()] = names(&STEPS);
const COUNT_NAMES: [&str; COUNTS.len()] = names(&COUNTS);

pub const WARPS: [&str; 8] = ["No warp", "Sync", "Bend", "Pinch", "Mirror", "FM", "Ring", "Grit"];
pub const FILTERS: [&str; 9] = ["Off", "Low 12", "Low 24", "High", "Band", "Notch", "Comb", "Vowel", "Phase"];
pub const WOBBLES: [&str; 5] = ["Round", "Triangle", "Punch", "Swell", "Gate"];
pub const SHAPES: [&str; 7] = ["Sine", "Triangle", "Saw up", "Saw down", "Square", "Random", "Drift"];
pub const SOURCES: [&str; 14] = [
    "No source", "Wobble", "LFO 1", "LFO 2", "Mod env", "Amp env", "Velocity", "Key", "Mod wheel", "Random", "Macro 1", "Macro 2",
    "Macro 3", "Macro 4",
];
pub const TARGETS: [&str; 17] = [
    "Nothing", "Pitch", "A position", "A warp", "A pitch", "A level", "B position", "B warp", "B pitch", "B level", "Cutoff",
    "Resonance", "Drive", "Noise", "Volume", "Pan", "Distortion",
];

/// One line per parameter: what it's called in the code, then what it is.
macro_rules! params {
    ($($id:ident = $param:expr;)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        #[repr(usize)]
        pub enum P { $($id),* }

        pub static PARAMS: [Param; [$(P::$id),*].len()] = [$($param),*];
    };
}

const fn ms(name: &'static str, label: &'static str, from: f32, to: f32, default: f32) -> Param {
    Param { name, label, unit: "ms", range: Range::Log(from, to), default }
}

const fn whole(name: &'static str, label: &'static str, unit: &'static str, from: i32, to: i32, default: f32) -> Param {
    Param { name, label, unit, range: Range::Whole(from, to), default }
}

const fn amount(name: &'static str) -> Param {
    Param { name, label: "", unit: "%", range: Range::Linear(-100.0, 100.0), default: 0.0 }
}

const fn fine(name: &'static str) -> Param {
    Param { name, label: "Fine", unit: "ct", range: Range::Linear(-100.0, 100.0), default: 0.0 }
}

params! {
    ATable = choice("A Table", "Table", &TABLE_NAMES, 0.0);
    APosition = pct("A Position", "Position", 0.0);
    AWarp = choice("A Warp Mode", "Warp", &WARPS, 0.0);
    AWarpAmount = pct("A Warp", "Warp", 0.0);
    AOctave = whole("A Octave", "Octave", "", -3, 3, 0.0);
    ASemi = whole("A Semitones", "Semi", "", -12, 12, 0.0);
    AFine = fine("A Fine");
    AVoices = whole("A Voices", "Voices", "", 1, 9, 1.0);
    ADetune = pct("A Detune", "Detune", 0.2);
    ASpread = pct("A Spread", "Spread", 0.6);
    ALevel = pct("A Level", "Level", 0.75);
    BTable = choice("B Table", "Table", &TABLE_NAMES, 0.0);
    BPosition = pct("B Position", "Position", 0.0);
    BWarp = choice("B Warp Mode", "Warp", &WARPS, 0.0);
    BWarpAmount = pct("B Warp", "Warp", 0.0);
    BOctave = whole("B Octave", "Octave", "", -3, 3, 0.0);
    BSemi = whole("B Semitones", "Semi", "", -12, 12, 0.0);
    BFine = fine("B Fine");
    BVoices = whole("B Voices", "Voices", "", 1, 9, 1.0);
    BDetune = pct("B Detune", "Detune", 0.2);
    BSpread = pct("B Spread", "Spread", 0.6);
    BLevel = pct("B Level", "Level", 0.0);
    SubShape = choice("Sub Shape", "Shape", &["Sine", "Tri", "Square"], 0.0);
    SubOctave = choice("Sub Octave", "Octave", &["0", "-1", "-2"], 1.0);
    SubLevel = pct("Sub Level", "Sub", 0.0);
    NoiseColor = pct("Noise Color", "Color", 0.6);
    NoiseLevel = pct("Noise Level", "Noise", 0.0);
    Volume = Param { name: "Volume", label: "Volume", unit: "dB", range: Range::Linear(-36.0, 12.0), default: 0.0 };
    Filter = choice("Filter", "Filter", &FILTERS, 2.0);
    Cutoff = Param { name: "Cutoff", label: "Cutoff", unit: "Hz", range: Range::Log(20.0, 20000.0), default: 20000.0 };
    Resonance = pct("Resonance", "Reso", 0.15);
    Drive = pct("Drive", "Drive", 0.0);
    KeyTrack = pct("Key Track", "Key", 0.0);
    WobbleShape = choice("Wobble Shape", "Shape", &WOBBLES, 0.0);
    WobbleStep = choice("Wobble Step", "Step", &STEP_NAMES, 1.0);
    Count1 = choice("Wobbles 1", "", &COUNT_NAMES, 2.0);
    Count2 = choice("Wobbles 2", "", &COUNT_NAMES, 2.0);
    Count3 = choice("Wobbles 3", "", &COUNT_NAMES, 3.0);
    Count4 = choice("Wobbles 4", "", &COUNT_NAMES, 3.0);
    Count5 = choice("Wobbles 5", "", &COUNT_NAMES, 2.0);
    Count6 = choice("Wobbles 6", "", &COUNT_NAMES, 2.0);
    Count7 = choice("Wobbles 7", "", &COUNT_NAMES, 4.0);
    Count8 = choice("Wobbles 8", "", &COUNT_NAMES, 1.0);
    Peak1 = pct("Wobble Height 1", "", 1.0);
    Peak2 = pct("Wobble Height 2", "", 1.0);
    Peak3 = pct("Wobble Height 3", "", 1.0);
    Peak4 = pct("Wobble Height 4", "", 1.0);
    Peak5 = pct("Wobble Height 5", "", 1.0);
    Peak6 = pct("Wobble Height 6", "", 1.0);
    Peak7 = pct("Wobble Height 7", "", 1.0);
    Peak8 = pct("Wobble Height 8", "", 1.0);
    AmpAttack = ms("Amp Attack", "Attack", 0.5, 8000.0, 2.0);
    AmpDecay = ms("Amp Decay", "Decay", 5.0, 12000.0, 600.0);
    AmpSustain = pct("Amp Sustain", "Sustain", 1.0);
    AmpRelease = ms("Amp Release", "Release", 3.0, 12000.0, 60.0);
    ModAttack = ms("Mod Attack", "Attack", 0.5, 8000.0, 1.0);
    ModDecay = ms("Mod Decay", "Decay", 5.0, 12000.0, 300.0);
    ModSustain = pct("Mod Sustain", "Sustain", 0.0);
    ModRelease = ms("Mod Release", "Release", 3.0, 12000.0, 100.0);
    Lfo1Shape = choice("LFO 1 Shape", "Shape", &SHAPES, 0.0);
    Lfo1Rate = choice("LFO 1 Rate", "Rate", &RATE_NAMES, 6.0);
    Lfo1Mode = choice("LFO 1 Mode", "Mode", &["On note", "Free", "Once"], 0.0);
    Lfo2Shape = choice("LFO 2 Shape", "Shape", &SHAPES, 0.0);
    Lfo2Rate = choice("LFO 2 Rate", "Rate", &RATE_NAMES, 3.0);
    Lfo2Mode = choice("LFO 2 Mode", "Mode", &["On note", "Free", "Once"], 1.0);
    Source1 = choice("Route 1 Source", "", &SOURCES, 0.0);
    Target1 = choice("Route 1 Target", "", &TARGETS, 0.0);
    Amount1 = amount("Route 1 Amount");
    Source2 = choice("Route 2 Source", "", &SOURCES, 0.0);
    Target2 = choice("Route 2 Target", "", &TARGETS, 0.0);
    Amount2 = amount("Route 2 Amount");
    Source3 = choice("Route 3 Source", "", &SOURCES, 0.0);
    Target3 = choice("Route 3 Target", "", &TARGETS, 0.0);
    Amount3 = amount("Route 3 Amount");
    Source4 = choice("Route 4 Source", "", &SOURCES, 0.0);
    Target4 = choice("Route 4 Target", "", &TARGETS, 0.0);
    Amount4 = amount("Route 4 Amount");
    Source5 = choice("Route 5 Source", "", &SOURCES, 0.0);
    Target5 = choice("Route 5 Target", "", &TARGETS, 0.0);
    Amount5 = amount("Route 5 Amount");
    Source6 = choice("Route 6 Source", "", &SOURCES, 0.0);
    Target6 = choice("Route 6 Target", "", &TARGETS, 0.0);
    Amount6 = amount("Route 6 Amount");
    Source7 = choice("Route 7 Source", "", &SOURCES, 0.0);
    Target7 = choice("Route 7 Target", "", &TARGETS, 0.0);
    Amount7 = amount("Route 7 Amount");
    Source8 = choice("Route 8 Source", "", &SOURCES, 0.0);
    Target8 = choice("Route 8 Target", "", &TARGETS, 0.0);
    Amount8 = amount("Route 8 Amount");
    Macro1 = pct("Macro 1", "Macro 1", 0.0);
    Macro2 = pct("Macro 2", "Macro 2", 0.0);
    Macro3 = pct("Macro 3", "Macro 3", 0.0);
    Macro4 = pct("Macro 4", "Macro 4", 0.0);
    DistMode = choice("Distortion Mode", "Mode", &["Tube", "Clip", "Fold", "Crush"], 0.0);
    DistDrive = pct("Distortion Drive", "Drive", 0.3);
    DistMix = pct("Distortion Mix", "Mix", 0.0);
    Squash = pct("Squash", "Squash", 0.0);
    Chorus = pct("Chorus", "Chorus", 0.0);
    Width = pct("Width", "Width", 0.5);
    DelayMix = pct("Delay Mix", "Delay", 0.0);
    DelayTime = choice("Delay Time", "Time", &RATE_NAMES, 7.0);
    DelayFeedback = pct("Delay Feedback", "Repeats", 0.4);
    ReverbMix = pct("Reverb Mix", "Reverb", 0.0);
    ReverbSize = pct("Reverb Size", "Size", 0.5);
    ArpMode = choice("Arp Mode", "Arp", &["Off", "Up", "Down", "Up-dn", "Random", "Chord"], 0.0);
    ArpRate = choice("Arp Rate", "Rate", &RATE_NAMES, 11.0);
    ArpOctaves = whole("Arp Octaves", "Octaves", "", 1, 4, 1.0);
    ArpGate = pct("Arp Gate", "Gate", 0.6);
    ArpSwing = pct("Arp Swing", "Swing", 0.0);
    Mode = choice("Play Mode", "Mode", &["Poly", "Mono", "Legato"], 0.0);
    Glide = Param { name: "Glide", label: "Glide", unit: "ms", range: Range::Linear(0.0, 500.0), default: 0.0 };
    BendRange = whole("Bend Range", "Bend", "", 1, 24, 2.0);
    Tune = Param { name: "Tune", label: "Tune", unit: "ct", range: Range::Linear(-100.0, 100.0), default: 0.0 };
}

pub const COUNT: usize = PARAMS.len();
pub const ROUTES: usize = 8;

impl From<P> for usize {
    fn from(p: P) -> usize {
        p as usize
    }
}

/// Every parameter at its default.
pub fn values() -> Values {
    Values::new(&PARAMS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_survive_the_trip_to_normalized_and_text() {
        ghostnote_kit::params::check(&PARAMS);
    }
}
