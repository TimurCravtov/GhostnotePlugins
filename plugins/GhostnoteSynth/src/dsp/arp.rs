//! The arpeggiator: turns held notes into a rhythm of single ones.

use ghostnote_kit::Note;
use ghostnote_kit::dsp::util::Rng;

/// Most notes it can hold, which is more than two hands can.
const HELD: usize = 24;

pub struct Settings {
    /// 1 up, 2 down, 3 up and down, 4 random, 5 all at once.
    pub mode: usize,
    /// Beats from one note to the next.
    pub rate: f32,
    pub octaves: usize,
    pub gate: f32,
    pub swing: f32,
}

pub struct Arp {
    held: [(u8, f32); HELD],
    count: usize,
    /// Notes that sound now.
    down: [u8; HELD],
    sounding: usize,
    /// Beats since the first note, or in the song.
    beat: f64,
    next: i64,
    /// When the sounding notes end.
    end: f64,
    at: usize,
    rate: f64,
    rng: Rng,
}

impl Arp {
    pub fn new() -> Self {
        Self { held: [(0, 0.0); HELD], count: 0, down: [0; HELD], sounding: 0, beat: 0.0, next: 0, end: 0.0, at: 0, rate: 0.0, rng: Rng::new(77) }
    }

    pub fn hold(&mut self, note: Note) {
        match note {
            Note::On { note, velocity } => {
                self.lift(note);
                if self.count == 0 {
                    (self.beat, self.next, self.at) = (0.0, 0, 0);
                }
                if self.count < HELD {
                    // Sorted, for going up and down.
                    let at = self.held[..self.count].iter().position(|h| h.0 > note).unwrap_or(self.count);
                    self.held.copy_within(at..self.count, at + 1);
                    self.held[at] = (note, velocity);
                    self.count += 1;
                }
            }
            Note::Off { note } => self.lift(note),
            Note::AllOff => self.count = 0,
        }
    }

    fn lift(&mut self, note: u8) {
        if let Some(i) = self.held[..self.count].iter().position(|h| h.0 == note) {
            self.held.copy_within(i + 1..self.count, i);
            self.count -= 1;
        }
    }

    /// Goes on by `beats` and plays what falls into them. `song` is where the song is, if it runs.
    pub fn advance(&mut self, s: &Settings, beats: f64, song: Option<f64>, mut play: impl FnMut(Note)) {
        let rate = s.rate as f64;
        if let Some(song) = song {
            if (song - self.beat).abs() > rate * 0.5 {
                // The song started or jumped.
                self.next = (song / rate).ceil() as i64;
                self.end = self.end.min(song);
            }
            self.beat = song;
        }
        if rate != self.rate {
            // Notes are counted in steps of the rate, which are others now.
            if self.rate != 0.0 {
                self.next = (self.beat / rate).ceil() as i64;
            }
            self.rate = rate;
        }
        let until = self.beat + beats;
        if self.sounding > 0 && (self.end < until || self.count == 0) {
            self.silence(&mut play);
        }
        // Every second note comes late.
        let start = |n: i64| n as f64 * rate + if n & 1 == 1 { s.swing as f64 * rate * 0.5 } else { 0.0 };
        if self.count > 0 && start(self.next) < until {
            self.silence(&mut play);
            let begins = start(self.next);
            let room = start(self.next + 1) - begins;
            self.end = begins + room * (0.05 + 0.93 * s.gate as f64);
            self.next += 1;
            self.strike(s, &mut play);
        }
        self.beat = until;
    }

    fn strike(&mut self, s: &Settings, play: &mut impl FnMut(Note)) {
        if s.mode == 5 {
            for i in 0..self.count {
                self.sound(self.held[i], 0, play);
            }
            return;
        }
        let total = self.count * s.octaves;
        let i = match s.mode {
            1 => self.at % total,
            2 => total - 1 - self.at % total,
            3 => {
                let round = (total * 2 - 2).max(1);
                let i = self.at % round;
                if i < total { i } else { round - i }
            }
            _ => (self.rng.unit() * total as f32) as usize % total,
        };
        self.at += 1;
        self.sound(self.held[i % self.count], i / self.count, play);
    }

    fn sound(&mut self, (note, velocity): (u8, f32), octave: usize, play: &mut impl FnMut(Note)) {
        let note = (note as usize + octave * 12).min(127) as u8;
        self.down[self.sounding] = note;
        self.sounding += 1;
        play(Note::On { note, velocity });
    }

    pub fn silence(&mut self, play: &mut impl FnMut(Note)) {
        for note in &self.down[..self.sounding] {
            play(Note::Off { note: *note });
        }
        self.sounding = 0;
    }

    pub fn held(&self) -> impl Iterator<Item = u8> + '_ {
        self.held[..self.count].iter().map(|h| h.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(mode: usize, octaves: usize, notes: &[u8], steps: usize) -> Vec<u8> {
        let mut arp = Arp::new();
        for n in notes {
            arp.hold(Note::On { note: *n, velocity: 1.0 });
        }
        let s = Settings { mode, rate: 0.25, octaves, gate: 0.5, swing: 0.0 };
        let mut played = Vec::new();
        let mut open = 0i32;
        // One short of the end, where the next note would begin.
        for _ in 0..steps * 25 - 1 {
            arp.advance(&s, 0.01, None, |n| match n {
                Note::On { note, .. } => {
                    played.push(note);
                    open += 1;
                }
                _ => open -= 1,
            });
            assert!((0..=notes.len() as i32).contains(&open));
        }
        played
    }

    #[test]
    fn it_goes_the_way_it_says() {
        assert_eq!(run(1, 2, &[64, 60], 5), [60, 64, 72, 76, 60]);
        assert_eq!(run(2, 1, &[60, 64, 67], 4), [67, 64, 60, 67]);
        assert_eq!(run(3, 1, &[60, 64, 67], 6), [60, 64, 67, 64, 60, 64]);
        assert_eq!(run(5, 1, &[60, 64], 2), [60, 64, 60, 64]);
        assert_eq!(run(3, 1, &[60], 3), [60, 60, 60]);
    }

    #[test]
    fn another_rate_takes_over_at_once() {
        for song in [None, Some(100.0)] {
            let mut arp = Arp::new();
            arp.hold(Note::On { note: 60, velocity: 1.0 });
            let mut counts = [0; 2];
            for i in 0..800 {
                let rate = if i < 400 { 0.25 } else { 1.0 };
                let s = Settings { mode: 1, rate, octaves: 1, gate: 0.5, swing: 0.0 };
                arp.advance(&s, 0.01, song.map(|b: f64| b + i as f64 * 0.01), |n| counts[i / 400] += matches!(n, Note::On { .. }) as i32);
            }
            assert!((15..=17).contains(&counts[0]) && (3..=5).contains(&counts[1]), "{counts:?}");
        }
    }

    #[test]
    fn it_follows_the_song() {
        let mut arp = Arp::new();
        arp.hold(Note::On { note: 60, velocity: 1.0 });
        let s = Settings { mode: 1, rate: 0.5, octaves: 1, gate: 0.5, swing: 0.0 };
        let mut at = Vec::new();
        for i in 0..200 {
            let song = 3.3 + i as f64 * 0.01;
            arp.advance(&s, 0.01, Some(song), |n| {
                if matches!(n, Note::On { .. }) {
                    at.push((song * 10.0).round() / 10.0);
                }
            });
        }
        assert_eq!(at, [3.5, 4.0, 4.5, 5.0]);
    }
}
