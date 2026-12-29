<div align="center">

# Cassette Retro Player

### Your digital music library as tactile, 3D mixtapes — on a hi-fi deck that actually behaves like one.

[![Version](https://img.shields.io/badge/Version-0.2.0-FFB000)](#)
[![Rust](https://img.shields.io/badge/Rust-2024-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![GPU](https://img.shields.io/badge/3D_Engine-wgpu-4B6BFF)](#)
[![License](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](LICENSE)
[![Platforms](https://img.shields.io/badge/Platforms-Windows_%7C_macOS_%7C_Linux-2EA44F)](#build-and-run)

<br/>

![Cassette Retro Player — 3D Cassette & Hi-Fi Tape Deck](docs/screenshots/player-deck.png)

</div>

---

**Cassette Retro Player** brings back the ritual of listening to full albums and mixtapes — without sacrificing speed or audio quality. Built from the ground up in **Rust** with a **GPU-accelerated 3D engine (`wgpu`)**, it ships as a single portable executable (~17 MB on Windows, zero runtime dependencies), launches instantly, decodes your music natively, and turns every folder, playlist, or blank tape into a physical 3D cassette you can customize, flip, rewind, and even record over.

## Visual Tour

<table>
  <tr>
    <td width="50%">
      <img src="docs/screenshots/library-shelf.png" alt="Cassette Shelf Gallery" />
      <p align="center"><b>Scrollable Cassette Shelf</b> — Spatial drag & drop with cascading displacement, single-level iPhone-style folders, live filter, <code>Sort</code>, side <code>List</code> panel, keyboard navigation, and blank cassettes (<code>C-46</code>–<code>C-120</code>).</p>
    </td>
    <td width="50%">
      <img src="docs/screenshots/design-editor.png" alt="Interactive 3D Design Editor" />
      <p align="center"><b>Interactive 3D Design Editor</b> — 22 vintage & studio designs baked at 3× Hi-DPI, adjustable shell translucency (0%–100%), animated Side A/B rotation, <code>Randomize</code>, and Wavefront <code>.obj</code> export.</p>
    </td>
  </tr>
  <tr>
    <td colspan="2" align="center">
      <img src="docs/screenshots/case-inlay.png" alt="Cassette Case J-Card Inlay" width="80%" />
      <p align="center"><b>Jewel-Case Inlay (<code>I</code>)</b> — Classic folded J-card tracklist for Side A & Side B displayed right beside the live 3D cassette with instant one-click track jump.</p>
    </td>
  </tr>
</table>

---

## Why It Feels Real

- **Real-Time 3D Cassettes (`wgpu` + 4× MSAA + 3× Hi-DPI Labels)**
  5 beveled shell architectures (`Standard`, `WideWindow`, `OvalWindow`, `CrystalClear`, `SmokedClear`), **22 distinct cassette designs** (from classic 70s/80s/90s hi-fi tapes to Vaporwave, Bauhaus, and Blueprint editions) baked at **3× resolution** (`2040×960`) with sRGB mipmaps and **16× anisotropic filtering**, physically accurate spool & guide-roller winding, dynamic wound magnetic tape packs, exact tangent tape ribbon, 180° 3D flip animation, subtle spring-back 3D orbit on drag, and **Wavefront `.obj`/`.mtl` export**.
- **Built-In Analog Cassette DSP (`TAPE` · `TYPE I / II / IV` · `DOLBY`)**
  Optional real-time cassette deck audio model right inside the audio engine — zero external plugins required. Models 2×-oversampled Jiles-Atherton magnetic saturation & hysteresis, pre/de-emphasis, 90 Hz head bump, tape formulation treble response (**Type I Normal**, **Type II Chrome**, **Type IV Metal**), wow & flutter, azimuth wander, modulation hiss, micro-dropouts, stereo crosstalk, and **Dolby NR** (-10 dB above 1.5 kHz). Bit-perfect passthrough when switched off.
- **Full-Metal Hi-Fi Tape Deck**
  Dual analog VU meters with needle inertia & peak LEDs, 3-digit rolling mechanical drum counter (`RESET` + `MEM` stop), elapsed/remaining display with track index (`01/05`), `AUTO REV` (`OFF` / `ONCE` / `LOOP`), track search (`|<<` / `>>|`), scoped `FIND` inside the active tape, vertical volume fader, authentic momentary/latched transport keys, and synthesized mechanism noises (`SND`).
- **Real-Tape Non-Destructive Recording (`REC`) & Write-Protect Tab**
  - Hold **`REC`** for 1 second (clockwise red progress circle) and release to latch `REC + PLAY` with mechanical click, live **VU L / VU R** recording meters, and lossless capture from **System Audio (`IN:SYS`, native WASAPI loopback on Windows)**, **Microphone (`IN:MIC`)**, or **System + Mic mixed (`IN:S+M`, real-time clock-paced dual-stream mixer with phase-continuous resampling)** as FLAC (if `ffmpeg` is available) or WAV.
  - **Non-destructive magnetic tape overwrite:** recordings splice directly over the current tape position (`clipStartSeconds` in the library descriptor) — splitting underlying tracks cleanly without ever touching your original audio files on disk.
  - **Write-protect tab:** music cassettes start read-only by default (pressing `REC` bounces the key back with a retro reject buzzer); create blank **`C-46` / `C-60` / `C-90` / `C-120`** cassettes writable by default or toggle the write-protect tab anytime in *Edit content*.
- **Spatial Shelf, iPhone-Style Folders & Drag-and-Drop Mixtapes**
  - **Spatial reordering with cascading displacement:** drag any cassette or folder across the gallery — drop onto empty slots, edges of other items (sliding neighbors smoothly in cascade), or insert new rows above/below the grid while respecting column count.
  - **Single-level iPhone-style folders:** drop a cassette onto the center of another to create a folder (automatically named after their shared artist when detected) or onto an existing folder to add it. Click any folder (2×2 mini-cassette glass icon) to open its overlay with inline renaming, per-folder `Sort`, internal reordering, and drag-out back to the shelf.
  - **Smart drag & drop import:** drop tracks, `.m3u`/`.m3u8` playlists, album folders (creating balanced cassettes with unique designs), or a **folder of album folders** (automatically creating a named cassette folder on the shelf). Navigate with arrow keys + `Enter`, filter live (`Ctrl+F`), open the side `List` panel, or click `Sort`.
- **Native Multi-Format Audio + EBU R 128**
  Decodes **MP3, FLAC, Ogg Vorbis, M4A/AAC, ALAC, WAV, and AIFF** natively in pure Rust (`symphonia` + `cpal`) with zero external dependencies — plus automatic `ffmpeg` fallback (if on `PATH`) for Opus, WMA, APE, WavPack, Musepack, and HE-AAC. Background **EBU R 128** scanning keeps every mixtape at balanced loudness.
- **Built for Everyday Listening**
  Side-by-side track editor with drag & drop, missing-file relocator, OS media keys (Windows SMTC, macOS Now Playing, Linux MPRIS), and multilingual UI (`en` / `de` / `es`). *(Fully compatible with existing `~/.cassettelibrary.json` libraries from the legacy Java prototype.)*

---

## Build and Run

Requires **Rust 1.89+** (`cargo` + `rustc`, recommended via [rustup](https://rustup.rs/) if your Linux distro ships an older compiler such as Debian 13's `1.85`).

- **Linux system dependencies** (for D-Bus/MPRIS & ALSA/PipeWire capture/playback):
  ```bash
  # Debian / Ubuntu
  sudo apt install pkg-config libdbus-1-dev libasound2-dev

  # Fedora
  sudo dnf install pkgconf-pkg-config dbus-devel alsa-lib-devel
  ```
- **Windows:** `.cargo/config.toml` automatically links the C runtime statically (`+crt-static`) and embeds the application icon & version metadata (`v0.2.0`) so the resulting executable is 100% standalone and portable.

```bash
# Run in release mode (recommended for full GPU + audio performance)
cargo run --release

# Build standalone portable executable
cargo build --release --locked
# Output: target/release/cassette-retro-player(.exe)

# Run all workspace unit tests
cargo test --workspace
```

---

## Keyboard Shortcuts

| Key | Action |
|---|---|
| `Space` | Play / Stop |
| `←` `→` | Rewind / Fast forward (in Player) · Navigate shelf (in Gallery) |
| `↑` `↓` `Enter` | Navigate shelf & load selected cassette (in Gallery) |
| `Page Up` `Page Down` | Track search back / forward |
| `Ctrl+F` | Focus live shelf filter (Gallery) · Find track in current tape (Player) |
| `I` / `Insert` | Open or close the cassette case inlay tracklist |
| `R` | Start / stop recording onto the current side |
| `0` | Reset tape counter to `000` |
| `Esc` / `Backspace` | Stop, then eject back to the shelf |
| `Ctrl` + Mouse Wheel | Resize shelf grid (2–10 columns) |
| Mouse Wheel (on cassette) | Adjust master volume |

---

## CLI Options

```bash
cassette-retro-player --help
```

| Flag | Environment Variable | Description |
|---|---|---|
| `--lang <en\|de\|es>` | `CASSETTE_LANGUAGE` | Override interface language |
| `--mechanic-volume <0..100>` | `CASSETTE_MECHANIC_VOLUME` | Mechanical click & motor noise level |
| `--record-folder <PATH>` | `CASSETTE_RECORD_FOLDER` | Destination folder for recordings (default `~/Cassette recordings`) |
| `--record-max-minutes <N>` | `CASSETTE_RECORD_MAXMINUTES` | Auto-stop limit for recordings (default `60`) |
| `--no-media-keys` | — | Disable OS media keys integration |
| `--silent` | — | Disable audio output |

---

## Architecture

Curious how the procedural 3D cassette mesh, 3× Hi-DPI mipmapped labels, translucent render passes, `TapeStage` analog DSP, non-destructive tape splicing, and lock-free audio ring buffer fit together? Read [ARCHITECTURE.md](ARCHITECTURE.md).

---

## License & Credits

- Licensed under the **Apache License, Version 2.0** — see [LICENSE](LICENSE) and [NOTICE](NOTICE).
- **Original idea, first version, and core cassette artwork:** Ismael Aguilera (`iams83`) — https://sourceforge.net/projects/cassette-retro-player/
- **Deck panel, VU meters, EBU R 128 loudness levelling, case inlay, search, relocator, mechanic sounds, blank cassettes, and `TapeStage` analog DSP model:** `ro0tf1sh`
- **3D cassette engine (translucent shells, tangent tape ribbon, guide rollers, 22 designs with 3× Hi-DPI labels, 3D flip & orbit, OBJ export), integrated deck controls, non-destructive tape overwrite & write-protect tab, spatial shelf reordering & single-level folders, and native Rust + `wgpu` rewrite:** Ismael Aguilera (`iams83`)
