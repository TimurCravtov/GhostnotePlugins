//! Presets as a plugin uses them. The sounds that come with a plugin are a pack in the same format
//! as anybody else's, see `docs/PRESETS.md`.

use ghostnote_presets::{File, Pack, Value};

use crate::About;
use crate::params::{Param, Range, Values};

pub struct Preset {
    pub name: String,
    pub group: String,
    /// Every parameter's normalized value, `None` for what presets leave alone.
    values: Vec<Option<f32>>,
}

impl About {
    /// The built-in presets. Read once, when the first of them is needed; reading allocates, so do
    /// it before the sound starts.
    pub fn sounds(&'static self) -> &'static [Preset] {
        self.sounds.get_or_init(|| self.pack().presets.iter().map(|p| Preset::new(self, p)).collect())
    }

    pub fn pack(&self) -> Pack {
        match ghostnote_presets::read(self.built_in, self.id) {
            Ok(File::Pack(pack)) => pack,
            other => unreachable!("every plugin tests its pack: {other:?}"),
        }
    }

    /// Where the player's presets are.
    pub fn folder(&self) -> Option<std::path::PathBuf> {
        ghostnote_presets::library::default_folder(self.short)
    }

    /// The current sound as a preset.
    pub fn capture(&self, name: &str, values: &Values) -> ghostnote_presets::Preset {
        let value = |(i, p): (usize, &Param)| {
            let plain = p.plain(values.get(i));
            let value = match p.range {
                Range::Choice(names) => Value::Choice(names[plain as usize].to_string()),
                Range::Percent => Value::Number(plain as f64 * 100.0),
                _ => Value::Number(plain as f64),
            };
            (p.name.to_string(), value)
        };
        ghostnote_presets::Preset {
            name: ghostnote_presets::clean(name),
            author: String::new(),
            category: (self.category)(values),
            values: self.params.iter().enumerate().filter(|(i, _)| !self.not_in_presets.contains(i)).map(value).collect(),
        }
    }
}

impl Preset {
    /// Values that are missing or make no sense here get the default, so presets from older and newer
    /// versions of the plugin still work.
    pub fn new(about: &About, p: &ghostnote_presets::Preset) -> Self {
        let mut values: Vec<_> = about.params.iter().map(|p| Some(p.default_normalized())).collect();
        for (name, value) in &p.values {
            let Some(i) = about.params.iter().position(|q| q.name == name) else { continue };
            let norm = match value {
                Value::Number(n) => about.params[i].from_number(*n as f32),
                Value::Choice(c) => about.params[i].from_choice(c),
            };
            if norm.is_some() {
                values[i] = norm;
            }
        }
        for i in about.not_in_presets {
            values[*i] = None;
        }
        Self { name: p.name.clone(), group: p.category.clone(), values }
    }

    /// Every parameter's normalized value, `None` for what presets leave alone.
    pub fn values(&self) -> impl Iterator<Item = (usize, Option<f32>)> + '_ {
        self.values.iter().copied().enumerate()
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
                let p = &values.params()[i];
                let now = if p.steps() > 0 { p.normalized(p.plain(values.get(i))) } else { values.get(i) };
                (v - now).abs() < 1e-3
            })
        })
    }
}

/// For the tests of the plugins: the built-in pack is understood, tidy and without doubles, and a
/// saved sound comes back the same.
pub fn check(about: &'static About) {
    let pack = about.pack();
    for p in &pack.presets {
        for (name, value) in &p.values {
            let param = about.params.iter().find(|q| q.name == name).unwrap_or_else(|| panic!("{}: no {name}", p.name));
            match value {
                Value::Number(n) => {
                    let norm = param.from_number(*n as f32).unwrap_or_else(|| panic!("{}: {name} is a choice", p.name));
                    let shown = param.plain(norm) * if matches!(param.range, Range::Percent) { 100.0 } else { 1.0 };
                    assert!((shown as f64 - n).abs() < 0.01 * n.abs().max(1.0), "{}: {name} is out of range", p.name);
                }
                Value::Choice(c) => assert!(param.from_choice(c).is_some(), "{}: {name} can't be {c}", p.name),
            }
        }
    }
    assert!(ghostnote_presets::write(&File::Pack(pack), about.id) == about.built_in, "the pack isn't written the way the plugin would");
    let sounds = about.sounds();
    for (i, p) in sounds.iter().enumerate() {
        let values = Values::new(about.params);
        p.apply(&values);
        let same: Vec<_> = sounds.iter().filter(|q| q.matches(&values)).map(|q| &q.name).collect();
        assert_eq!(same, [&p.name]);
        assert!(sounds[..i].iter().all(|q| q.name != p.name), "two presets are called {}", p.name);
    }

    let values = Values::new(about.params);
    for i in 0..about.params.len() {
        values.set(i, (i as f32 * 0.37 + 0.123).fract());
    }
    let file = File::Preset(about.capture("  Mine\t", &values));
    let Ok(File::Preset(p)) = ghostnote_presets::read(&ghostnote_presets::write(&file, about.id), about.id) else { panic!() };
    assert_eq!((p.name.as_str(), p.values.len()), ("Mine", about.params.len() - about.not_in_presets.len()));
    let back = Values::new(about.params);
    Preset::new(about, &p).apply(&back);
    for i in about.not_in_presets {
        back.set(*i, values.get(*i));
    }
    for (i, p) in about.params.iter().enumerate() {
        assert!((p.plain(back.get(i)) - p.plain(values.get(i))).abs() < 0.002 * p.plain(1.0).abs().max(0.01), "{}", p.name);
    }
    assert!(Preset::new(about, &p).matches(&values));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::ABOUT;

    #[test]
    fn the_pack_of_the_sample_is_fine() {
        check(&ABOUT);
    }

    #[test]
    fn unknown_values_fall_back_to_the_default() {
        let p = |tone: Value, amp: Value| {
            let odd = |name: &str, v| (name.to_string(), v);
            let values = vec![odd("Flanger", Value::Number(3.0)), odd("Tone", tone), odd("Amp", amp), odd("Volume", Value::Number(12.0))];
            let p = ghostnote_presets::Preset { name: "Odd".into(), author: String::new(), category: String::new(), values };
            Preset::new(&ABOUT, &p).values().map(|v| v.1).collect::<Vec<_>>()
        };
        assert_eq!(p(Value::Number(1e30), Value::Choice("Fuzz".into())), [Some(1.0), Some(0.0), None]);
        assert_eq!(p(Value::Choice("Loud".into()), Value::Number(2.0)), [Some(0.5), Some(0.0), None]);
    }
}
