//! A small plugin for the tests of this crate.

use std::sync::OnceLock;

use crate::params::{Param, Range, Values, choice, pct};
use crate::ui::hardware::Finish;
use crate::ui::paint::Canvas;
use crate::ui::{Control, Face, Kind, Scene};
use crate::{About, Controllers, Engine, Event, Time};

struct Silence;

impl Engine for Silence {
    fn process(&mut self, _: &Values, _: Controllers, _: Time, _: &[Event], _: &mut [f32], _: &mut [f32]) {}

    fn view(&self, _: &mut [f32]) {}
}

struct Plain;

impl Face for Plain {
    fn back(&self, _: &mut Canvas, _: usize) {}

    fn page(&self, _: &Values) -> usize {
        0
    }

    fn controls(&self, _: usize) -> Vec<Control> {
        vec![
            Control { id: 0, area: [100.0, 100.0, 80.0, 104.0], kind: Kind::Knob(Finish::Black) },
            Control { id: 1, area: [200.0, 100.0, 120.0, 22.0], kind: Kind::List },
        ]
    }

    fn live(&self, _: usize, _: &Values) -> bool {
        true
    }

    fn motion(&mut self, _: &mut Canvas, _: &Scene) {}

    fn lively(&self, _: &[f32]) -> bool {
        false
    }

    fn motion_boxes(&self) -> Vec<[f32; 4]> {
        Vec::new()
    }
}

static PARAMS: [Param; 3] = [
    pct("Tone", "Tone", 0.5),
    choice("Amp", "Amp", &["Off", "Quiet", "Loud"], 0.0),
    Param { name: "Volume", label: "Volume", unit: "dB", range: Range::Linear(-60.0, 6.0), default: 0.0 },
];

const PACK: &str = r#"{
  "format": "ghostnote-pack",
  "version": 1,
  "plugin": "sample",
  "name": "Sample",
  "author": "Ann",
  "presets": [
    {
      "name": "Soft",
      "category": "One",
      "values": {
        "Tone": 20
      }
    },
    {
      "name": "Hard",
      "category": "One",
      "values": {
        "Tone": 90,
        "Amp": "Loud"
      }
    },
    {
      "name": "Low",
      "category": "Two",
      "values": {
        "Amp": "Loud"
      }
    }
  ]
}
"#;

pub static ABOUT: About = About {
    name: "Sample",
    short: "Sample",
    id: "sample",
    version: "0.0.0",
    class_id: [1, 2, 3, 4],
    magic: b"SAMPLE01",
    params: &PARAMS,
    not_in_presets: &[2],
    built_in: PACK,
    category: |_| "One".to_string(),
    shelves: None,
    engine: |_| Box::new(Silence),
    view: 0,
    face: || Box::new(Plain),
    phrase: |_, _, _| Vec::new(),
    bpm: 120.0,
    beats: 4.0,
    sounds: OnceLock::new(),
};
