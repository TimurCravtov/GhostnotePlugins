# Ghostnote Guitar

A VST3 instrument that plays seven guitars: single-coil, humbucker and hollow-body electrics, steel
and nylon acoustics, a 12-string and a bass. No samples are used. Each string is a physical model,
picked at a point along its length and heard through pickups or a wooden body, then an amp, a cabinet
and effects.

**[Play it in your browser](https://timurcravtov.github.io/GhostnotePlugins/plugins/guitar/)** ·
[Download](https://github.com/TimurCravtov/GhostnotePlugins/releases) · [Changelog](CHANGELOG.md)

![The window of Ghostnote Guitar](page/media/clean-chime.png)

It is an instrument, not an effect: it turns notes into guitar. The window is Windows only for now;
on macOS and Linux your DAW shows the parameters as a list.

## Playing it

- **Chords** are laid out on the strings the way a hand would play them, and strummed. Strum sets the
  time between strings, Stroke the direction.
- **Solo** mode plays one string at a time. Overlapping notes slide or hammer on; Glide sets how fast.
- **Mute soft** palm-mutes every note with a velocity below half. One pattern can then mix muted
  chugs and open chords.
- **Double** plays the part twice and spreads the takes left and right.
- **Tuning** goes from standard down to Drop A. A "Drop" tuning lowers the thickest string a whole step
  more, so that low power chords fit under one finger. Notes keep their pitch; they are played on other
  frets, and lower notes become reachable. Presets leave the tuning alone.
- The fretboard in the window is playable: click a fret or drag across the strings.
- Pitch bend covers two semitones, the mod wheel adds vibrato, the sustain pedal holds notes.
- Knobs: drag up and down, Shift for fine steps, double-click to reset.

## Build

From the root of the repository, after `npm install`:

```sh
npm run package -- guitar --bundle-only   # build/<system>/Ghostnote Guitar.vst3
```

Copy that folder to your VST3 folder, or leave out `--bundle-only` to get an installer.

## Working on it

The sound is in `src/dsp`, the parameters in `src/params.rs`, presets in `src/presets.rs`, the VST3 side
in `src/plugin.rs`, the window in `src/ui` and the browser demo in `src/web.rs`.

```sh
cargo test --release -p ghostnote-guitar                                   # tuning, playing, presets, no allocation
cargo run --release -p ghostnote-guitar --example render -- out            # every preset as a WAV
cargo run --release -p ghostnote-guitar --example measure                  # tuning and decay in numbers
cargo run --release -p ghostnote-guitar --example screenshot -- out 2      # the window as PNG files
```
