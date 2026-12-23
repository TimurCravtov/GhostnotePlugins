# Ghostnote Orchestra

A VST3 instrument that plays a symphony orchestra: 46 instruments and four ensembles made of them. No
samples are used. Every sound is calculated from how the instrument works: how its spectrum opens up
when it is played louder, the resonances of its body or bell, its breath or bow noise, and how its
bars, skins and strings ring. That makes it small and quick to load. It doesn't sound like a recording
of a real orchestra; for that you need a sample library.

**[Play it in your browser](https://plugins.ghostnotedaw.com/plugins/orchestra/)** ·
[Download](https://github.com/TimurCravtov/GhostnotePlugins/releases) · [Changelog](CHANGELOG.md)

![The window of Ghostnote Orchestra](page/media/tutti.png)

The window works on Windows and macOS; on Linux your DAW shows the parameters as a list for now.

| Family | Instruments |
| --- | --- |
| Strings | Violins, Violas, Cellos, Double Basses, and a solo player of each |
| Woodwinds | Piccolo, Flute, Alto Flute, Oboe, English Horn, Clarinet, Bass Clarinet, Bassoon, Contrabassoon |
| Brass | Trumpet, Cornet, French Horn, Trombone, Bass Trombone, Tuba, and sections of trumpets, horns and trombones |
| Percussion | Timpani, Bass Drum, Snare Drum, Crash Cymbals, Suspended Cymbal, Tam-tam, Triangle, Tambourine, Xylophone, Marimba, Vibraphone, Glockenspiel, Tubular Bells |
| Harp, keys and choir | Harp, Piano, Celesta, Harpsichord, Organ, Choir Women, Choir Men |
| Ensembles | Full Strings, Full Winds, Full Brass, Tutti: each note goes to the instruments that would play it |

## Playing it

One copy of the plugin plays one instrument, so give each instrument its own channel.

- **Choose** an instrument from its family, or by its dot on the stage. The keyboard shows its range in
  white. Notes outside it play too, but a real player couldn't.
- **Play on the picture**: click or drag over strings, bars, bells, organ pipes and timpani. What is
  blown or sung goes from low on the left to high on the right. In the picture of an ensemble, a click
  chooses one of its instruments.
- **Loudness** changes the tone, not only the level. It comes from the velocity and the Dynamics knob,
  which can be automated. The mod wheel makes a crescendo from there.
- **Articulations**

| | Bowed, blown and sung | Struck and plucked |
| --- | --- | --- |
| Long | as long as the key is down | rings |
| Short | staccato | stopped when the key is released |
| Accent | a hard start | a harder blow |
| Swell | grows for two seconds | a roll that grows |
| Tremolo | fast bowing; flutter-tongue for winds | a roll |
| Pizzicato | plucked strings; short for the others | short |
| Muted | with a mute | damped |

- **Key switches**: the notes 0 to 6 (C-1 to F#-1), far below every instrument, choose the articulation
  in that order, so one pattern can change it. Moving the articulation yourself takes over again.
- **Legato** plays one note at a time and slides to the next while keys overlap. Glide sets how fast.
- **Looseness** is how much the players of a section differ in time and pitch.
- **Seating** spreads the instruments over the stage as an orchestra sits, **Distance** moves the back
  rows away. Turn both down for a solo.
- Drums without a pitch are at C4; other keys tune them up and down.
- Pitch bend covers two semitones and the sustain pedal holds notes.
- Knobs: drag up and down, Shift for fine steps, double-click to reset.

## Build

From the root of the repository, after `npm install`:

```sh
npm run package -- orchestra --bundle-only   # build/<system>/Ghostnote Orchestra.vst3
```

Copy that folder to your VST3 folder, or leave out `--bundle-only` to get an installer.

## Working on it

The instruments are numbers in `src/dsp/model.rs`, the notes are made in `src/dsp/voice.rs`, the parameters are in
`src/params.rs` and the window in `src/ui`, with a drawing of each instrument in `src/ui/picture`. What it shares with the other plugins is in `crates/kit`. Projects save an
instrument by its place in the list, so add new ones at the end.

```sh
cargo test --release -p ghostnote-orchestra                                    # tuning, dynamics, articulations, no allocation
cargo run --release -p ghostnote-orchestra --example render -- out             # every preset as a WAV, with level and load
cargo run --release -p ghostnote-orchestra --example screenshot -- out 2       # the window as PNG files; add `all` for every instrument
```
