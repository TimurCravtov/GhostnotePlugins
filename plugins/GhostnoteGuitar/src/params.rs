//! The plugin's parameters. Their order and names are saved in projects and preset files, so only add
//! new ones at the end and never rename any, see `ghostnote_kit::params`.

use ghostnote_kit::params::{Param, Range, Values, choice, names, pct};

use crate::dsp::model::{MODELS, TUNINGS};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub enum P {
    Guitar,
    Pickup,
    Tone,
    Body,
    PickPosition,
    PickHardness,
    PickNoise,
    Sustain,
    StringAge,
    PalmMute,
    SoftMute,
    Release,
    Resonance,
    Mode,
    Glide,
    Strum,
    StrumDirection,
    VibratoDepth,
    VibratoRate,
    Tune,
    DoubleTrack,
    Width,
    Amp,
    Gain,
    Bass,
    Mid,
    Treble,
    Presence,
    Cabinet,
    AmpLevel,
    Compressor,
    Chorus,
    DelayMix,
    DelayTime,
    DelayFeedback,
    ReverbMix,
    ReverbSize,
    Volume,
    Tuning,
}

pub const COUNT: usize = P::Tuning as usize + 1;

const GUITARS: [&str; MODELS.len()] = {
    let mut names = [""; MODELS.len()];
    let mut i = 0;
    while i < names.len() {
        names[i] = MODELS[i].name;
        i += 1;
    }
    names
};

pub const DELAY_TIMES: [(&str, f32); 9] = [
    ("1/16", 0.25),
    ("1/8 T", 1.0 / 3.0),
    ("1/16 D", 0.375),
    ("1/8", 0.5),
    ("1/4 T", 2.0 / 3.0),
    ("1/8 D", 0.75),
    ("1/4", 1.0),
    ("1/4 D", 1.5),
    ("1/2", 2.0),
];
const DELAY_NAMES: [&str; DELAY_TIMES.len()] = names(&DELAY_TIMES);

pub static PARAMS: [Param; COUNT] = [
    choice("Guitar", "Guitar", &GUITARS, 0.0),
    pct("Pickup", "Pickup", 0.5),
    pct("Tone", "Tone", 0.8),
    pct("Body", "Body", 0.6),
    Param { name: "Pick Position", label: "Position", unit: "%", range: Range::Linear(4.0, 48.0), default: 14.0 },
    pct("Pick Hardness", "Hardness", 0.7),
    pct("Pick Noise", "Scrape", 0.35),
    pct("Sustain", "Sustain", 0.6),
    pct("String Age", "Age", 0.2),
    pct("Palm Mute", "Palm mute", 0.0),
    choice("Soft Notes Palm Muted", "Mute soft", &["Off", "On"], 0.0),
    Param { name: "Release", label: "Release", unit: "ms", range: Range::Log(30.0, 6000.0), default: 160.0 },
    pct("Resonance", "Resonance", 0.15),
    choice("Play Mode", "Mode", &["Chords", "Solo"], 0.0),
    Param { name: "Glide", label: "Glide", unit: "ms", range: Range::Linear(0.0, 250.0), default: 25.0 },
    Param { name: "Strum", label: "Strum", unit: "ms", range: Range::Linear(0.0, 60.0), default: 12.0 },
    choice("Strum Direction", "Stroke", &["Down", "Up", "Both"], 0.0),
    Param { name: "Vibrato Depth", label: "Vibrato", unit: "ct", range: Range::Linear(0.0, 60.0), default: 0.0 },
    Param { name: "Vibrato Rate", label: "Rate", unit: "Hz", range: Range::Linear(3.0, 8.0), default: 5.2 },
    Param { name: "Tune", label: "Fine tune", unit: "ct", range: Range::Linear(-100.0, 100.0), default: 0.0 },
    choice("Double Track", "Double", &["Off", "On"], 0.0),
    pct("Width", "Width", 0.8),
    choice("Amp", "Amp", &["Direct", "Clean", "Crunch", "Lead"], 1.0),
    pct("Amp Gain", "Gain", 0.4),
    pct("Amp Bass", "Bass", 0.5),
    pct("Amp Mid", "Mid", 0.5),
    pct("Amp Treble", "Treble", 0.5),
    pct("Amp Presence", "Presence", 0.5),
    choice("Cabinet", "Cabinet", &["Off", "1x12", "4x12", "8x10"], 1.0),
    Param { name: "Amp Level", label: "Level", unit: "dB", range: Range::Linear(-24.0, 12.0), default: 0.0 },
    pct("Compressor", "Comp", 0.0),
    pct("Chorus", "Chorus", 0.0),
    pct("Delay Mix", "Delay", 0.0),
    choice("Delay Time", "Time", &DELAY_NAMES, 5.0),
    pct("Delay Feedback", "Repeats", 0.35),
    pct("Reverb Mix", "Reverb", 0.15),
    pct("Reverb Size", "Size", 0.45),
    Param { name: "Volume", label: "Volume", unit: "dB", range: Range::Linear(-36.0, 12.0), default: 0.0 },
    choice("Tuning", "Tuning", &TUNINGS, 0.0),
];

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

    #[test]
    fn table_order_matches_the_ids() {
        assert_eq!(PARAMS[P::Guitar as usize].name, "Guitar");
        assert_eq!(PARAMS[P::PalmMute as usize].name, "Palm Mute");
        assert_eq!(PARAMS[P::StrumDirection as usize].name, "Strum Direction");
        assert_eq!(PARAMS[P::Amp as usize].name, "Amp");
        assert_eq!(PARAMS[P::Cabinet as usize].name, "Cabinet");
        assert_eq!(PARAMS[P::DelayTime as usize].name, "Delay Time");
        assert_eq!(PARAMS[P::Volume as usize].name, "Volume");
    }
}
