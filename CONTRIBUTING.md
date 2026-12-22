# Contributing

Bug reports and fixes are welcome. For a bigger change, open an issue first. By contributing you
agree that your work is published under the [Apache License 2.0](LICENSE).

## Adding a plugin

`crates/kit` has what all plugins share: the VST3 side, the window with its controls and preset
picker, preset files and the browser demo. A plugin describes itself in one `About` in `src/lib.rs`,
brings an `Engine` that makes the sound and a `Face` that lays out its window, and calls
`ghostnote_kit::vst3!` and `ghostnote_kit::web!`.

Everything about a plugin lives in `plugins/<name>`; the website, installers and releases find it there.

| File | What it is for |
| --- | --- |
| `plugin.json` | Without it the website, installers and releases leave the plugin out, so a new one can wait on `main` until it is ready. Short name (`slug`) for addresses, tags and commands, name, crate, bundle id, texts, systems where it has a window, cover picture |
| `Cargo.toml` | The crate, built as `cdylib` and `rlib`. Its `version` is the plugin's version |
| `README.md`, `CHANGELOG.md` | The changelog needs a `## <version>` part; it becomes the release notes |
| `presets/Ghostnote.gnpack` | The sounds it comes with, in the [preset format](docs/PRESETS.md) that all plugins share, read with `crates/presets` |
| `src/lib.rs` | The `About` of the plugin |
| `examples/screenshot.rs` | Draws the window into PNG files: `npm run media` runs it |
| `page/index.astro` | The page, wrapped in `PluginPage`, which adds title, download and demo |
| `page/cover.png` | The picture on the home page, written by `npm run media` |
| `page/og.png` | The picture that chats and social networks show for a link to the plugin, written by `npm run og` |

Give each plugin its own VST3 class id and never change it, nor the ids of its parameters: they are
saved in people's projects. The names of parameters and choices are saved in preset files, so keep them too.

## Browser demos

`ghostnote_kit::web!` compiles the plugin's own sound and window to WebAssembly behind plain functions. The
page calls them from `site/src/scripts/demo.ts` (window) and `site/public/demo/worklet.js` (sound).

| Functions | Job |
| --- | --- |
| `audio_new`, `audio_param`, `audio_note`, `audio_process`, `audio_left`, `audio_right` | Sound |
| `audio_view`, `view_len`, `window_view` | What the window shows of the sound, copied between the two |
| `window_new`, `window_width`, `window_height`, `window_tick`, `window_render` | Drawing |
| `window_down`, `window_move`, `window_up`, `window_leave` | Mouse |
| `param_count`, `window_params`, `window_note` | What the user changed or played |
| `presets`, `presets_len`, `window_load`, `window_preset` | Presets |
| `window_wheel` | Scrolling the open preset picker |
| `window_request`, `window_text`, `window_text_len`, `window_text_new`, `window_save`, `window_install` | Saving, sharing and installing presets: the window asks, the page shows a file dialog |
| `window_phrase`, `window_phrase_len`, `phrase_seconds` | What the Play button plays |

WebAssembly cannot flush denormal numbers, which makes fading sounds very slow. Every feedback path has
to do it itself; see `flush` in `crates/kit/src/dsp/util.rs`.

## Releasing

1. Raise `version` in the plugin's `Cargo.toml`, run `cargo check` to update `Cargo.lock`, and describe
   the changes in its `CHANGELOG.md`.
2. Push to `main`.

`release.yml` builds the plugin on all three systems, installs it with its own installer, tests it with
[pluginval](https://github.com/Tracktion/pluginval) and publishes what passed as `<name>-v<version>`.
Then the website offers the new files. A platform that failed is tried again on the next push.
