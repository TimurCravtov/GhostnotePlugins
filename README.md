# Ghostnote Plugins

Free, open-source VST3 plugins for [Ghostnote](https://github.com/TimurCravtov/Ghostnote) and every
other DAW that loads VST3.

**[Website](https://plugins.ghostnotedaw.com/)** · play every plugin in the browser, then download it.

| Plugin | What it is | Try it | Download |
| --- | --- | --- | --- |
| [**Ghostnote Guitar**](plugins/GhostnoteGuitar) | Seven modelled guitars and basses with amp, cabinets and effects | [In the browser](https://plugins.ghostnotedaw.com/plugins/guitar/) | [Releases](https://github.com/TimurCravtov/GhostnotePlugins/releases) |
| [**Ghostnote Synth**](plugins/GhostnoteSynth) | A wavetable synthesizer for dubstep, with a lane that draws the wobble | [In the browser](https://plugins.ghostnotedaw.com/plugins/synth/) | [Releases](https://github.com/TimurCravtov/GhostnotePlugins/releases) |
| [**Ghostnote Orchestra**](plugins/GhostnoteOrchestra) | A symphony orchestra of 46 instruments and four ensembles, without samples | [In the browser](https://plugins.ghostnotedaw.com/plugins/orchestra/) | [Releases](https://github.com/TimurCravtov/GhostnotePlugins/releases) |

![Ghostnote Guitar](plugins/GhostnoteGuitar/page/cover.png)

You can save your own sounds, install other people's and share packs of them. All plugins use the same
[preset files](docs/PRESETS.md), their built-in sounds included.

## Install

| System | File | Goes to |
| --- | --- | --- |
| Windows 10+ | `…-windows-x64-setup.exe` | `C:\Program Files\Common Files\VST3` |
| macOS 11+ | `…-macos.pkg` (Apple silicon and Intel) | `/Library/Audio/Plug-Ins/VST3` |
| Linux x86-64 | `…-linux-x64.tar.gz`, run `install.sh` | `~/.vst3` |

The installers are not signed yet, so Windows and macOS ask before running them. The
[install page](https://plugins.ghostnotedaw.com/install/) shows what to click.

## Build

You need [Rust](https://rustup.rs) and [Node.js](https://nodejs.org) 22 or newer.

```sh
npm install
npm run package -- guitar        # installer and archive for your system, in dist-plugins/
cargo test --release             # every plugin's tests
```

On Windows the installer also needs [NSIS](https://nsis.sourceforge.io). To get only the plugin
folder, in `build/`, add `--bundle-only`.

The website, with the browser demos:

```sh
rustup target add wasm32-unknown-unknown
npm run dev
```

## What is where

| Path | What it holds |
| --- | --- |
| `plugins/<name>` | One plugin: its code, tests, changelog and `plugin.json` |
| `plugins/<name>/page` | Its page on the website, with pictures |
| `installer` | Installers for Windows and Linux (macOS is in `scripts/package.mjs`) |
| `scripts` | Building, packing, releasing, demos and pictures |
| `site` | What all website pages share ([Astro](https://astro.build)) |

[CONTRIBUTING.md](CONTRIBUTING.md) explains how to add a plugin and how releases work.

## License

[Apache License 2.0](LICENSE), **attribution required**: when you pass on a plugin or its code,
changed or not, include the license and the [NOTICE](NOTICE) file. Music you make with the plugins is
yours, with no credit needed.

VST is a registered trademark of Steinberg Media Technologies GmbH.
