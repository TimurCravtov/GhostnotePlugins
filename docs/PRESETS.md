# Preset files

All Ghostnote plugins use the same two kinds of file. The sounds that come with a plugin are such a
file too: the guitar's are in
[`plugins/GhostnoteGuitar/presets/Ghostnote.gnpack`](../plugins/GhostnoteGuitar/presets/Ghostnote.gnpack).

| File | Holds |
| --- | --- |
| `.gnpreset` | One sound |
| `.gnpack` | A pack of sounds with a name and an author |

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
  `Tuning`.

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

## In code

`crates/presets` reads and writes both. `version` only goes up when older plugins could not make sense
of a file any more; they then say that they need an update instead of loading it wrongly.
