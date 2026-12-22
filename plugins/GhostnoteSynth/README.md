# Ghostnote Synth

A VST3 wavetable synthesizer for dubstep and everything around it: wobbles, growls and reese basses, but
also leads, keys, pads and arpeggios. Nothing is sampled. All waves are calculated when the plugin starts.

**[Play it in your browser](https://timurcravtov.github.io/GhostnotePlugins/plugins/synth/)** ·
[Download](https://github.com/TimurCravtov/GhostnotePlugins/releases) · [Changelog](CHANGELOG.md)

![The window of Ghostnote Synth](page/media/window.png)

The window is Windows only for now; on macOS and Linux your DAW shows the parameters as a list.

## How it works

- **Oscillators A and B** read waves out of 16 tables. Drag the white dot in the circle to move through a
  table. Warp bends the wave: FM and Ring use the other oscillator, even when its level is 0. Voices, Detune and
  Spread stack up to nine copies.
- **Sub** goes around the filter and the distortion and stays in the middle, so the low end stays clean.
- **Filter**: Vowel speaks from oo to ee as Cutoff goes up; Comb is a tuned echo.
- **Wobble** is a lane of eight steps. Each has a number of wobbles and a height, which you draw into it. The lane
  follows the song, so a pattern always lands on the same beats; without a song it starts with the first key.
- **Routes** connect a source to a target. The wobble does nothing until a route sends it somewhere, usually
  to Cutoff or a position. For pitch, 50% is an octave and 5% a light vibrato.
- **LFOs** start with every note, run freely with the song, or run once.
- **Squash** presses three bands together, from above and below. A lot of the dubstep sound is in it.
- Pitch bend covers the range set by Bend, the mod wheel is a source for routes, the sustain pedal holds notes.
- The wobble and bass presets sound an octave below the key: play them around C3, F2 is the F of most dubstep.
- Presets leave Volume and Tune alone.
- Knobs: drag up and down, Shift for fine steps, double-click to reset.

## Build

From the root of the repository, after `npm install`:

```sh
npm run package -- synth --bundle-only   # build/<system>/Ghostnote Synth.vst3
```

Copy that folder to your VST3 folder, or leave out `--bundle-only` to get an installer.

## Working on it

The sound is in `src/dsp`, with the voices in `engine.rs`; the parameters are in `src/params.rs` and the window in
`src/ui`. What it shares with the other plugins is in `crates/kit`.

```sh
cargo test --release -p ghostnote-synth                                    # tuning, playing, presets, no allocation
cargo run --release -p ghostnote-synth --example render -- out             # every preset as a WAV, with level and load
cargo run --release -p ghostnote-synth --example screenshot -- out 2       # the window as PNG files
```
