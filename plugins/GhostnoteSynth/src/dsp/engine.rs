use ghostnote_kit::params::Values;
use ghostnote_kit::{Controllers, Engine, Event, Time};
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
pub struct Synth;
impl Synth { pub fn new(_: f32) -> Self { Self } }
impl Engine for Synth {
    fn process(&mut self, _: &Values, _: Controllers, _: Time, _: &[Event], l: &mut [f32], r: &mut [f32]) { l.fill(0.0); r.fill(0.0); }
    fn view(&self, _: &mut [f32]) {}
}
