# Preset files

All Ghostnote plugins use the same two kinds of file. The sounds that come with a plugin are such a
file too: the guitar's are in
[`plugins/GhostnoteGuitar/presets/Ghostnote.gnpack`](../plugins/GhostnoteGuitar/presets/Ghostnote.gnpack).

| File | Holds |
| --- | --- |
| `.gnpreset` | One sound |
| `.gnpack` | A pack of sounds with a name and an author |

A pack is one file with all its presets inside, so it can be sent as it is.

## Saving, sharing and installing

Click the preset's name in the plugin to open the picker.

- **Save sound...** writes the current sound into your presets folder. Its file name becomes its name.
- **Install...** adds presets and packs from anywhere. Dropping the files on the window does the same. A
  file is never replaced: a namesake gets a number.
- **Share...**, next to a pack or your own presets, writes them into one `.gnpack`.
- **Folder** opens your presets folder. Delete or rename files there.

The folder is `Documents/Ghostnote/Presets/Guitar`. The plugin reads it when the picker opens:

```text
Late Night.gnpreset      listed under "My presets"
Rainy Days.gnpack        a pack
Live set/                a folder of .gnpreset files is shown as a pack too
```

The plugin has its window on Windows only for now, so elsewhere it plays only its built-in presets. The
demo on the website saves presets as downloads and forgets installed ones when the page is closed.

## What is inside

Both are JSON in UTF-8, so they can be read, compared and edited as text. They hold only names and
numbers, never code.

## A preset

```json
{
  "format": "ghostnote-preset",
  "version": 1,
  "plugin": "ghostnote-guitar",
  "name": "Rainy Window",
  "author": "Ann",
  "category": "Electric",
  "values": {
    "Guitar": "Hollow-body",
    "Tone": 45,
    "Release": 420,
    "Delay Time": "1/8 D"
  }
}
```

- `name` is required, `author` and `category` are optional. Each may have 60 characters. The cover is
  drawn from the name, so a preset needs no picture.
- `values` uses the names the DAW shows for the plugin's parameters. Numbers are in the unit the plugin
  shows: `45` is 45%, `420` is 420 ms. Choices are written by name.
- A value that is missing gets the plugin's default. Names a plugin doesn't know are skipped, and
  numbers out of range are moved to the nearest end. That keeps old presets working in newer plugins
  and the other way round.
- What belongs to the song and not to the sound is ignored. For the guitar that is `Volume`, `Tune` and
  `Tuning`, for the synth `Volume` and `Tune`.

## A pack

```json
{
  "format": "ghostnote-pack",
  "version": 1,
  "plugin": "ghostnote-guitar",
  "name": "Rainy Days",
  "author": "Ann",
  "presets": [
    { "name": "Rainy Window", "category": "Electric", "values": { "Tone": 45 } }
  ]
}
```

A preset in a pack leaves out `format`, `version` and `plugin`. Its author is the pack's unless it names
another. A pack can hold 1000 presets and be 4 MB long.

## Categories of the guitar

`Electric`, `Hollow`, `Acoustic` and `Bass`.

## Categories of the synth

`Wobble`, `Bass`, `Lead`, `Keys`, `Pad` and `Arp`. A sound saved in the plugin gets `My sounds`.

## In code

`crates/presets` reads and writes both, and `library` in it looks after the presets folder. `version` only goes up when older plugins could not make sense
of a file any more; they then say that they need an update instead of loading it wrongly.
