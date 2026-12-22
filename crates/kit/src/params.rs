//! What a parameter is: its range and how its values are written out.
//!
//! Hosts see every parameter as `0..=1` ("normalized"); [`Param::plain`] turns that into the
//! real value. The position in the plugin's table is the id, which is saved in projects, so never
//! renumber them: only add new ones at the end. Their names, and those of the choices, are saved in
//! preset files, so never rename them either.

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// Parameters only MIDI controllers move (through the host's controller mapping).
pub const PITCH_BEND: u32 = 1000;
pub const MOD_WHEEL: u32 = 1001;
pub const SUSTAIN_PEDAL: u32 = 1002;
/// Loads one of the presets; its value is only ever derived from the others, never saved.
pub const PRESET: u32 = 1003;

#[derive(Clone, Copy)]
pub enum Range {
    /// Percent, stored as `0..=1`.
    Percent,
    Linear(f32, f32),
    /// Even steps on the knob are even ratios of the value.
    Log(f32, f32),
    /// Whole numbers from the first to the last.
    Whole(i32, i32),
    Choice(&'static [&'static str]),
}

pub struct Param {
    pub name: &'static str,
    /// Label under the knob.
    pub label: &'static str,
    pub unit: &'static str,
    pub range: Range,
    /// Default as a plain value (choice index, percent as `0..=1`).
    pub default: f32,
}

pub const fn pct(name: &'static str, label: &'static str, default: f32) -> Param {
    Param { name, label, unit: "%", range: Range::Percent, default }
}

pub const fn choice(name: &'static str, label: &'static str, names: &'static [&'static str], default: f32) -> Param {
    Param { name, label, unit: "", range: Range::Choice(names), default }
}

/// The names of a table of choices with something attached to each.
pub const fn names<T: Copy, const N: usize>(table: &[(&'static str, T); N]) -> [&'static str; N] {
    let mut names = [""; N];
    let mut i = 0;
    while i < N {
        names[i] = table[i].0;
        i += 1;
    }
    names
}

impl Param {
    pub fn plain(&self, norm: f32) -> f32 {
        let n = norm.clamp(0.0, 1.0);
        match self.range {
            Range::Percent => n,
            Range::Linear(lo, hi) => lo + (hi - lo) * n,
            Range::Log(lo, hi) => lo * (hi / lo).powf(n),
            Range::Whole(lo, hi) => (lo as f32 + (hi - lo) as f32 * n).round(),
            Range::Choice(names) => (n * (names.len() - 1) as f32).round(),
        }
    }

    pub fn normalized(&self, plain: f32) -> f32 {
        match self.range {
            Range::Percent => plain,
            Range::Linear(lo, hi) => (plain - lo) / (hi - lo),
            Range::Log(lo, hi) => (plain.max(lo) / lo).ln() / (hi / lo).ln(),
            Range::Whole(lo, hi) => (plain - lo as f32) / (hi - lo) as f32,
            Range::Choice(names) => plain / (names.len() - 1) as f32,
        }
        .clamp(0.0, 1.0)
    }

    pub fn default_normalized(&self) -> f32 {
        self.normalized(self.default)
    }

    /// Number of steps between the ends, 0 for a continuous parameter (as VST3 counts them).
    pub fn steps(&self) -> i32 {
        match self.range {
            Range::Choice(names) => names.len() as i32 - 1,
            Range::Whole(lo, hi) => hi - lo,
            _ => 0,
        }
    }

    /// The value as text, without its unit.
    pub fn number(&self, norm: f32) -> String {
        let v = self.plain(norm);
        match self.range {
            Range::Percent => format!("{:.0}", v * 100.0),
            Range::Choice(names) => names[v as usize].to_string(),
            _ if self.unit == "dB" => format!("{v:+.1}"),
            _ if self.unit == "Hz" && v < 100.0 => format!("{v:.1}"),
            _ => format!("{v:.0}"),
        }
    }

    pub fn text(&self, norm: f32) -> String {
        match self.unit {
            "" => self.number(norm),
            "%" => format!("{}%", self.number(norm)),
            unit => format!("{} {unit}", self.number(norm)),
        }
    }

    /// Reads a number in the unit that is shown. `None` for choices and for what is no number.
    pub fn from_number(&self, shown: f32) -> Option<f32> {
        match self.range {
            Range::Choice(_) => None,
            _ if !shown.is_finite() => None,
            Range::Percent => Some(self.normalized(shown / 100.0)),
            _ => Some(self.normalized(shown)),
        }
    }

    pub fn from_choice(&self, name: &str) -> Option<f32> {
        let Range::Choice(names) = self.range else { return None };
        let i = names.iter().position(|n| n.eq_ignore_ascii_case(name))?;
        Some(self.normalized(i as f32))
    }

    /// Reads what [`text`](Self::text) or [`number`](Self::number) wrote.
    pub fn parse(&self, text: &str) -> Option<f32> {
        let text = text.trim();
        if let Range::Choice(_) = self.range {
            return self.from_choice(text);
        }
        let end = text.find(|c: char| !(c.is_ascii_digit() || "+-.".contains(c))).unwrap_or(text.len());
        self.from_number(text[..end].parse().ok()?)
    }
}

/// Current normalized values, shared by the audio thread, the host and the window.
pub struct Values {
    params: &'static [Param],
    now: Vec<AtomicU32>,
}

impl Values {
    pub fn new(params: &'static [Param]) -> Self {
        Self { params, now: params.iter().map(|p| AtomicU32::new(p.default_normalized().to_bits())).collect() }
    }

    pub fn params(&self) -> &'static [Param] {
        self.params
    }

    pub fn get(&self, i: usize) -> f32 {
        f32::from_bits(self.now[i].load(Relaxed))
    }

    pub fn set(&self, i: usize, norm: f32) {
        if norm.is_finite() {
            self.now[i].store(norm.clamp(0.0, 1.0).to_bits(), Relaxed);
        }
    }

    pub fn plain(&self, p: impl Into<usize>) -> f32 {
        let i = p.into();
        self.params[i].plain(self.get(i))
    }

    pub fn choice(&self, p: impl Into<usize>) -> usize {
        self.plain(p) as usize
    }

    pub fn set_plain(&self, p: impl Into<usize>, plain: f32) {
        let i = p.into();
        self.set(i, self.params[i].normalized(plain));
    }
}

/// For the tests of the plugins: every value survives being normalized and written as text.
pub fn check(params: &[Param]) {
    for (i, p) in params.iter().enumerate() {
        assert!(params[..i].iter().all(|q| q.name != p.name), "two parameters are called {}", p.name);
        assert!((p.plain(p.default_normalized()) - p.default).abs() < 1e-3 * p.default.abs().max(1.0), "{}", p.name);
        for i in 0..=10 {
            let n = p.normalized(p.plain(i as f32 / 10.0));
            let back = p.parse(&p.text(n)).unwrap_or_else(|| panic!("{}: {}", p.name, p.text(n)));
            assert!((back - n).abs() < 0.03, "{}: {n} became {back}", p.name);
        }
    }
}
