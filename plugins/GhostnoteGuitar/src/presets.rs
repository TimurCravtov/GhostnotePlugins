//! The sounds that come with the plugin: a pack in the same format as anybody else's, see
//! `docs/PRESETS.md`.

use std::sync::LazyLock;

use ghostnote_presets::{File, Pack, Value};

use crate::params::{COUNT, P, P::*, PARAMS, Param, Range, Values};

/// The name of this plugin in preset files. Never change it.
pub const PLUGIN: &str = "ghostnote-guitar";

const BUILT_IN: &str = include_str!("../presets/Ghostnote.gnpack");

/// Volume and tuning belong to the song, not the sound: presets neither set nor save them.
const NOT_IN_PRESETS: [P; 3] = [Volume, Tune, Tuning];

/// A preset as this plugin uses it.
pub struct Preset {
    pub name: String,
    pub group: String,
    /// Every parameter's normalized value.
    values: [Option<f32>; COUNT],
}

/// Read once, when the first of them is needed. [`load`] does it before the sound starts.
pub static PRESETS: LazyLock<Vec<Preset>> = LazyLock::new(|| built_in().presets.iter().map(Preset::new).collect());

/// Reads the presets, which allocates, so that the audio thread doesn't have to.
pub fn load() {
    LazyLock::force(&PRESETS);
}

pub fn built_in() -> Pack {
    match ghostnote_presets::read(BUILT_IN, PLUGIN) {
        Ok(File::Pack(pack)) => pack,
        other => unreachable!("tested below: {other:?}"),
    }
}

/// Where the player's presets are.
pub fn folder() -> Option<std::path::PathBuf> {
    ghostnote_presets::library::default_folder("Guitar")
}

/// The current sound as a preset.
pub fn capture(name: &str, values: &Values) -> ghostnote_presets::Preset {
    let value = |(i, p): (usize, &Param)| {
        let plain = p.plain(values.get(i));
        let value = match p.range {
            Range::Choice(names) => Value::Choice(names[plain as usize].to_string()),
            Range::Percent => Value::Number(plain as f64 * 100.0),
            _ => Value::Number(plain as f64),
        };
        (p.name.to_string(), value)
    };
    let in_presets = |(i, _): &(usize, &Param)| NOT_IN_PRESETS.iter().all(|p| *p as usize != *i);
    ghostnote_presets::Preset {
        name: ghostnote_presets::clean(name),
        author: String::new(),
        category: ["Electric", "Electric", "Hollow", "Acoustic", "Acoustic", "Acoustic", "Bass"][values.choice(Guitar)].to_string(),
        values: PARAMS.iter().enumerate().filter(in_presets).map(value).collect(),
    }
}

impl Preset {
    /// Values that are missing or make no sense here get the default, so presets from older and newer
    /// versions of the plugin still work.
    pub fn new(p: &ghostnote_presets::Preset) -> Self {
        let mut values = std::array::from_fn(|i| Some(PARAMS[i].default_normalized()));
        for (name, value) in &p.values {
            let Some(i) = PARAMS.iter().position(|q| q.name == name) else { continue };
            let norm = match value {
                Value::Number(n) => PARAMS[i].from_number(*n as f32),
                Value::Choice(c) => PARAMS[i].from_choice(c),
            };
            if norm.is_some() {
                values[i] = norm;
            }
        }
        for p in NOT_IN_PRESETS {
            values[p as usize] = None;
        }
        Self { name: p.name.clone(), group: p.category.clone(), values }
    }

    /// Every parameter's normalized value, `None` for what presets leave alone.
    pub fn values(&self) -> impl Iterator<Item = (usize, Option<f32>)> + '_ {
        self.values.iter().copied().enumerate()
    }

    /// Which guitar the preset plays, as a position in `MODELS`.
    pub fn guitar(&self) -> usize {
        self.values[Guitar as usize].map_or(0, |v| PARAMS[Guitar as usize].plain(v) as usize)
    }

    pub fn apply(&self, values: &Values) {
        for (i, v) in self.values() {
            if let Some(v) = v {
                values.set(i, v);
            }
        }
    }

    /// Whether `values` still hold this preset, untouched.
    pub fn matches(&self, values: &Values) -> bool {
        self.values().all(|(i, v)| {
            v.is_none_or(|v| {
                // A host may leave a choice between two steps.
                let now = match PARAMS[i].range {
                    Range::Choice(_) => PARAMS[i].normalized(PARAMS[i].plain(values.get(i))),
                    _ => values.get(i),
                };
                (v - now).abs() < 1e-3
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_built_in_value_is_understood() {
        let pack = built_in();
        for p in &pack.presets {
            for (name, value) in &p.values {
                let param = PARAMS.iter().find(|q| q.name == name).unwrap_or_else(|| panic!("{}: no {name}", p.name));
                match value {
                    Value::Number(n) => {
                        let norm = param.from_number(*n as f32).unwrap_or_else(|| panic!("{}: {name} is a choice", p.name));
                        let shown = param.plain(norm) * if param.unit == "%" && matches!(param.range, Range::Percent) { 100.0 } else { 1.0 };
                        assert!((shown as f64 - n).abs() < 0.01 * n.abs().max(1.0), "{}: {name} is out of range", p.name);
                    }
                    Value::Choice(c) => assert!(param.from_choice(c).is_some(), "{}: {name} can't be {c}", p.name),
                }
            }
            assert!(["Electric", "Hollow", "Acoustic", "Bass"].contains(&p.category.as_str()), "{}", p.name);
        }
        // The file looks the way the plugin itself would write it.
        assert_eq!(ghostnote_presets::write(&File::Pack(pack), PLUGIN), BUILT_IN);
    }

    #[test]
    fn presets_are_distinct() {
        for (i, p) in PRESETS.iter().enumerate() {
            let values = Values::default();
            p.apply(&values);
            let matching: Vec<_> = PRESETS.iter().enumerate().filter(|(_, q)| q.matches(&values)).map(|(k, _)| k).collect();
            assert_eq!(matching, [i], "{}", p.name);
        }
    }

    #[test]
    fn a_saved_sound_comes_back_the_same() {
        let values = Values::default();
        for i in 0..COUNT {
            values.set(i, (i as f32 * 0.37 + 0.123).fract());
        }
        let file = File::Preset(capture("  Mine\t", &values));
        let Ok(File::Preset(p)) = ghostnote_presets::read(&ghostnote_presets::write(&file, PLUGIN), PLUGIN) else { panic!() };
        assert_eq!(p.name, "Mine");
        assert_eq!(p.values.len(), COUNT - NOT_IN_PRESETS.len());
        let back = Values::default();
        Preset::new(&p).apply(&back);
        for p in NOT_IN_PRESETS {
            back.set(p as usize, values.get(p as usize));
        }
        for (i, p) in PARAMS.iter().enumerate() {
            assert!((p.plain(back.get(i)) - p.plain(values.get(i))).abs() < 0.002 * p.plain(1.0).abs().max(0.01), "{}", p.name);
        }
        assert!(Preset::new(&p).matches(&values));
    }

    #[test]
    fn unknown_values_fall_back_to_the_default() {
        let odd = |name: &str, v| (name.to_string(), v);
        let p = Preset::new(&ghostnote_presets::Preset {
            name: "Odd".into(),
            author: String::new(),
            category: String::new(),
            values: vec![
                odd("Flanger", Value::Number(3.0)),
                odd("Amp", Value::Choice("Fuzz".into())),
                odd("Cabinet", Value::Number(2.0)),
                odd("Tone", Value::Number(1e30)),
                odd("Volume", Value::Number(12.0)),
            ],
        });
        for (i, v) in p.values() {
            let expected = match i {
                _ if i == Tone as usize => Some(1.0),
                _ if NOT_IN_PRESETS.iter().any(|q| *q as usize == i) => None,
                _ => Some(PARAMS[i].default_normalized()),
            };
            assert_eq!(v, expected, "{}", PARAMS[i].name);
        }
    }
}
