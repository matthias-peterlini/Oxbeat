<div align="center">

<img src="assets/icon.png" width="96" alt="Oxbeat icon">

# Oxbeat

**Open it and make music.**
A free, friendly music studio for Windows, macOS and Linux.

[![CI](https://github.com/matthias-peterlini/Oxbeat/actions/workflows/ci.yml/badge.svg)](https://github.com/matthias-peterlini/Oxbeat/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/matthias-peterlini/Oxbeat)](https://github.com/matthias-peterlini/Oxbeat/releases)
[![License: GPL v3](https://img.shields.io/badge/license-GPL--3.0--or--later-blue)](LICENSE)
![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-informational)

[Website](https://oxbeat.it) ·
[Download](https://github.com/matthias-peterlini/Oxbeat/releases) ·
[Sound packs](https://github.com/matthias-peterlini/Oxbeat-beats) ·
[Build from source](#build-from-source)

</div>

![The note editor](docs/screenshots/editor.png)

Oxbeat has the "plug in a keyboard and play" feel of GarageBand, and it runs everywhere.
There is no account, no subscription and no setup screen: the first thing you see is a
track that already makes sound.

## What you can do

| | |
|---|---|
| **Start** | Pick a style (pop, hip-hop, trap, lo-fi, house, rock, funk, reggaeton) and get eight bars of drums, bass, chords and a tune to build on. |
| **Loops** | Beats, fills, bass lines, chords, arpeggios and melodies, written on the spot in your song's key and tempo. |
| **Chords** | Smart chords: seven pads (or keys `1`–`7`) for the chords of the song's key. Change the key and your notes move with it. |
| **Play** | Plug in a MIDI keyboard and it just works, or play from the computer keyboard or the on-screen keys and drum pads. |
| **Sounds** | Built-in synths and drum kits, plus a sound browser that loads SoundFont (SF2), SFZ and plain audio files. |
| **Sound packs** | Download free pianos, drums, saxophones, flutes and a full General MIDI set from inside the app. |
| **Record** | Record what you play as notes, or your voice or an instrument through a microphone, with a level meter and monitoring. |
| **Edit** | Move, stretch, split and duplicate clips. Draw and fix notes in a piano roll, or program beats on a drum grid. Quantize in one click. |
| **Effects** | Reverb, delay, EQ, compressor, distortion, chorus, noise gate, de-esser and pitch correction, with one-click vocal presets. |
| **Plug-ins** | Play VST3 instruments and use VST3 effects (Valhalla, Surge XT, Vital and the rest). Turn their knobs in Oxbeat or open their own window; their settings are saved with the song. |
| **Mix** | A mixer with faders, pan and meters for every track, and a master limiter so a loud song never distorts. |
| **Master** | One-click mastering styles: Balanced, Warm, Punchy, Bright & Loud. |
| **Stay in time** | Metronome, count-in before recording, and a loop range for practising a section. |
| **Share** | Export your song as MP3 or WAV, or its notes as a MIDI file. Import MIDI files from other apps. |
| **Relax** | Undo and redo everything. A safety copy is kept as you work and offered back after a crash. |

<table>
<tr>
<td><img src="docs/screenshots/starters.png" alt="New Song with style starters"><br><sub>Start a song from a style</sub></td>
<td><img src="docs/screenshots/loops.png" alt="The loop library"><br><sub>Loops in your song's key</sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/chords.png" alt="Smart chord pads"><br><sub>Smart chords</sub></td>
<td><img src="docs/screenshots/mastering.png" alt="Mixer with mastering styles"><br><sub>Mixer and mastering</sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/effects.png" alt="Effects with knobs"><br><sub>Effects: sound flows left to right</sub></td>
<td><img src="docs/screenshots/mixer.png" alt="The mixer"><br><sub>Mixer and master</sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/beats.png" alt="The drum grid"><br><sub>Drum grid</sub></td>
<td><img src="docs/screenshots/editor.png" alt="The piano roll"><br><sub>Piano roll</sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/plugins.png" alt="A VST3 synth and effect"><br><sub>VST3 instruments and effects</sub></td>
<td></td>
</tr>
</table>

## Download

Get the installer for your system from the
[Releases page](https://github.com/matthias-peterlini/Oxbeat/releases):

| System | File |
|---|---|
| Windows 10 / 11 | the `.exe` installer |
| macOS (Apple Silicon) | the `.dmg` ending in `aarch64-apple-darwin` |
| macOS (Intel) | the `.dmg` ending in `x86_64-apple-darwin` |
| Linux | the `.AppImage` (any distribution) or the `.deb` (Debian, Ubuntu) |

The builds are not code-signed yet, so Windows SmartScreen and macOS Gatekeeper will ask
before the first launch ("More info → Run anyway" on Windows; right-click → Open on macOS).

## Shortcuts

| Key | Does |
|---|---|
| `Space` | Play / stop |
| `R` | Record on the selected track |
| `Enter` | Back to the start |
| `A` – `K`, `W` `E` `T` `Y` `U` | Play notes (or drum pads) |
| `Z` / `X` | Octave down / up |
| `1` – `7` | Play chords (with Smart Chords on) |
| `Ctrl+Z` / `Ctrl+Shift+Z` | Undo / redo |
| `Ctrl+C` / `Ctrl+V` | Copy the selected clip / paste it on the selected track at the playhead |
| `Ctrl+D` | Duplicate the selected clip |
| `Ctrl+T` | Split the selected clip at the playhead |
| `Delete` | Delete the selected note or clip |
| `Ctrl+S` / `Ctrl+O` / `Ctrl+N` | Save / open / new song |
| `Ctrl` + scroll | Zoom the arrangement in and out |
| `Ctrl+E` | Export the song |

On macOS use `Cmd` where this says `Ctrl`. Hold `Shift` while dragging a clip for finer
steps; double-click a clip to edit its notes, or an empty lane to start a new one.
Right-click a track to rename, duplicate, move or delete it, and click the key in the
display to change it.

## Sound packs

Packs live in [Oxbeat-beats](https://github.com/matthias-peterlini/Oxbeat-beats) and are
installed from **Add Track → Store**. Every pack is free to use in your own music and ships
with its licence. You can also point the browser at any `.sf2`, `.sfz` or audio file on your
disk.

## Build from source

You need [Rust](https://rustup.rs) (stable).

Linux also needs a few system libraries:

```bash
sudo apt-get install -y libasound2-dev libudev-dev libxkbcommon-dev libgtk-3-dev
```

Then:

```bash
cargo run --release
```

Run the tests with `cargo test`.

## How it is built

Oxbeat is written in Rust. The interface is [egui](https://github.com/emilk/egui); audio and
MIDI go through [cpal](https://github.com/RustAudio/cpal) and
[midir](https://github.com/Boddlnagg/midir). The audio engine runs on its own real-time thread
and never allocates, locks or touches the disk there; everything heavy is prepared elsewhere
and handed over through lock-free queues. VST3 plug-ins are hosted with
[vst3-host](https://github.com/HelgeSverre/rust-vst3-host); they are looked at in a separate
process first, so a broken plug-in can't crash the app, and the audio thread only ever *tries*
a plug-in's lock, so the window never makes it wait. A project is a folder (`MySong.oxbeat`) holding a
readable `project.json` and your recordings.

### Plug-in tests

`tools/test-vst3` builds two tiny VST3 plug-ins (a synth and a gain effect) that the tests load:

```sh
tools/test-vst3/bundle.sh
OXBEAT_TEST_VST3=$PWD/tools/test-vst3/target/vst3 cargo test plugin
```

Oxbeat looks for plug-ins in the usual VST3 folders, in folders added from the Plug-ins list,
and in any listed in `OXBEAT_VST3_PATH`.

## Website

The site at [oxbeat.it](https://oxbeat.it) lives in [`site/`](site): plain HTML and CSS served
by a Cloudflare Worker. Preview it with `npx wrangler dev --config site/wrangler.jsonc` and
publish it with `npx wrangler deploy` from the `site` folder.

## Contributing

Bug reports, ideas and pull requests are welcome. Please run `cargo fmt`, `cargo clippy
--all-targets -- -D warnings` and `cargo test` before opening a pull request.

## License

Oxbeat is free software under the [GNU General Public License v3.0 or later](LICENSE).
Bundled fonts: Inter (SIL Open Font License) and Lucide icons (ISC). MP3 export uses
[shine-rs](https://github.com/wshon/shine-rs) (LGPL).
