# Ghostnote Plugins: agent notes

VST3 plugins in Rust, their installers and the website. Overview in `README.md`; how to add a plugin,
the browser demo functions and releasing are in `CONTRIBUTING.md`.

## Commands

```sh
cargo test --release                 # debug builds are too slow for the playing tests
npm run package -- guitar            # installer and archive for this system, in dist-plugins/
npm run package -- guitar --platform windows   # from Linux: needs mingw-w64, nsis, zip and the x86_64-pc-windows-gnu target
npm run dev                          # website with demos; needs the wasm32-unknown-unknown target
npm run build                        # the same, built into dist/
npm run media                        # redraws plugins/*/page/media after a change to a window
npm run og                           # redraws the link previews (og.png) from covers and texts; needs Chrome or Edge
```

Check a VST3 with pluginval: `pluginval --strictness-level 8 --validate "<path>.vst3"`. Under wine its
window test hangs with any plugin, so add `--skip-gui-tests` there.

## Rules

- Never change a plugin's class id or renumber its parameters: they are saved in projects. Add new
  parameters at the end.
- Never rename a parameter or a choice either: preset files (`docs/PRESETS.md`) use their names.
- Shared code (VST3, window, preset picker, demo) is in `crates/kit`; a change there reaches every plugin.
- A plugin without a `plugin.json` is unfinished: nothing releases it and the website leaves it out.
- Built-in presets are `plugins/<name>/presets/Ghostnote.gnpack`, read by `crates/presets` like anybody else's.
- `process` must not allocate, lock or panic; `tests/playing.rs` checks allocation.
- Pages of a plugin go in `plugins/<name>/page`; only shared parts go in `site/`.
- The website only offers files that a release has (`scripts/releases.mjs`). Don't hard-code downloads.
- Pushing a new version to `main` publishes a release.
- Don't commit built plugins, installers or `.wasm` files.
- Keep `NOTICE` complete when adding fonts, samples or pictures. Library licenses are collected when packing.
- The Ghostnote repository still has its own copy of the guitar in `crates/guitar-vst`.

## Git

Conventional commits, the machine's git identity, no attribution to an assistant.
