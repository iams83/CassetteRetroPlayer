<div align="center">

# Cassette Retro Player

### Your digital music library as tactile, 3D mixtapes — on a hi-fi deck that actually behaves like one.

[![Rust](https://img.shields.io/badge/Rust-2024-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![GPU](https://img.shields.io/badge/3D_Engine-wgpu-4B6BFF)](#)
[![License](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](LICENSE)
[![Platforms](https://img.shields.io/badge/Platforms-Windows_%7C_macOS_%7C_Linux-2EA44F)](#build-and-run)

<br/>

![Cassette Retro Player — 3D Cassette & Hi-Fi Tape Deck](docs/screenshots/player-deck.png)

</div>

---

**Cassette Retro Player** brings back the ritual of listening to full albums and mixtapes — without sacrificing speed or audio quality. Built from the ground up in **Rust** with a **GPU-accelerated 3D engine (`wgpu`)**, it launches instantly, sips RAM, decodes your music natively, and turns every folder or playlist into a physical cassette you can customize, flip in 3D, rewind, and inspect.

## Visual Tour

<table>
  <tr>
    <td width="50%">
      <img src="docs/screenshots/library-shelf.png" alt="Cassette Shelf Gallery" />
      <p align="center"><b>Scrollable Cassette Shelf</b> — Live instant filter, folder drag & drop, and automatic unique designs for every new tape.</p>
    </td>
    <td width="50%">
      <img src="docs/screenshots/design-editor.png" alt="Interactive 3D Design Editor" />
      <p align="center"><b>Interactive 3D Design Editor</b> — 22 vintage & studio designs, adjustable shell translucency (0%–100%), one-click <code>Randomize</code>, and Wavefront <code>.obj</code> export.</p>
    </td>
  </tr>
  <tr>
    <td colspan="2" align="center">
      <img src="docs/screenshots/case-inlay.png" alt="Cassette Case J-Card Inlay" width="78%" />
      <p align="center"><b>Jewel-Case Inlay (<code>I</code>)</b> — Classic folded J-card tracklist for Side A & Side B displayed right beside the live 3D cassette with instant track jump.</p>
    </td>
  </tr>
</table>

---

## Why It Feels Real

- **Real-Time 3D Cassettes (`wgpu` + 4× MSAA)**
  5 beveled shell architectures (`Standard`, `WideWindow`, `OvalWindow`, `CrystalClear`, `SmokedClear`), **22 distinct cassette designs** (from classic 70s/80s/90s hi-fi tapes to Vaporwave, Bauhaus, and Blueprint editions), dynamic wound magnetic tape packs, exact tangent running tape ribbon over spinning guide rollers, 180° 3D flip animation, subtle spring-back 3D orbit on drag, and **Wavefront `.obj`/`.mtl` export**.
- **Full-Metal Hi-Fi Tape Deck**
  Dual analog VU meters with needle inertia & peak LEDs, 3-digit rolling mechanical drum counter (`RESET` + `MEM` stop), elapsed/remaining display, `AUTO REV` (`OFF` / `ONCE` / `LOOP`), track search (`|<<` / `>>|`), vertical volume fader, authentic momentary/latched transport keys, and synthesized mechanism clicks & motor noises.
- **Instant Drag & Drop Mixtapes**
  Drop individual tracks, `.m3u`/`.m3u8` playlists, or entire **album folders** (even a parent directory full of albums) — each new tape is balanced across Side A & B and automatically styled with a distinct design and retro palette.
- **Native Multi-Format Audio + EBU R 128**
  Decodes **MP3, FLAC, Ogg Vorbis, M4A/AAC, ALAC, WAV, and AIFF** natively in pure Rust (`symphonia` + `cpal`) with zero external dependencies — plus automatic `ffmpeg` fallback (if on `PATH`) for Opus, WMA, APE, WavPack, Musepack, and HE-AAC. Background **EBU R 128** scanning keeps every mixtape at consistent volume.
- **Record Straight to Tape (`REC`)**
  Capture system audio loopback (native WASAPI loopback on Windows) or microphone input directly onto a cassette side as lossless FLAC (when `ffmpeg` is available) or WAV.
- **Built for Everyday Listening**
  Live accent-insensitive shelf filtering (`Ctrl+F`), side-by-side track editor with drag & drop, missing-file relocator, OS media keys (Windows SMTC, macOS Now Playing, Linux MPRIS), and multilingual UI (`en` / `de` / `es`). *(Fully compatible with existing `~/.cassettelibrary.json` libraries from the legacy Java prototype.)*

---

## Build and Run

Requires the [Rust toolchain](https://rustup.rs/) (`cargo` + `rustc`).

```bash
# Run in release mode (recommended for full GPU + audio performance)
cargo run --release

# Build standalone optimized executable
cargo build --release
# Output: target/release/cassette-retro-player(.exe)

# Run workspace unit tests
cargo test --workspace
```

---

## Keyboard Shortcuts

| Key | Action |
|---|---|
| `Space` | Play / Stop |
| `←` `→` | Rewind / Fast forward |
| `Page Up` `Page Down` | Track search back / forward |
| `Ctrl+F` | Focus live search / find a track |
| `I` / `Insert` | Open or close the cassette case inlay tracklist |
| `R` | Start / stop recording onto the current side |
| `0` | Reset tape counter to `000` |
| `Esc` / `Backspace` | Stop, then eject back to the shelf |
| `Ctrl` + Mouse Wheel | Resize shelf grid (2–10 columns) |

---

## CLI Options

```bash
cassette-retro-player --help
```

| Flag | Environment Variable | Description |
|---|---|---|
| `--lang <en\|de\|es>` | `CASSETTE_LANGUAGE` | Override interface language |
| `--mechanic-volume <0..100>` | `CASSETTE_MECHANIC_VOLUME` | Mechanical click & motor noise level |
| `--record-folder <PATH>` | `CASSETTE_RECORD_FOLDER` | Destination folder for recordings |
| `--record-max-minutes <N>` | `CASSETTE_RECORD_MAXMINUTES` | Auto-stop limit for recordings (default `60`) |
| `--no-media-keys` | — | Disable OS media keys integration |
| `--silent` | — | Disable audio output |

---

## Architecture

Curious how the procedural 3D cassette mesh, translucent render passes, lock-free audio ring buffer, and EBU R 128 worker fit together? Read [ARCHITECTURE.md](ARCHITECTURE.md).

---

## License & Credits

- Licensed under the **Apache License, Version 2.0** — see [LICENSE](LICENSE) and [NOTICE](NOTICE).
- **Original idea, first version, and core cassette artwork:** Ismael Aguilera (`iams83`) — https://sourceforge.net/projects/cassette-retro-player/
- **Deck panel, VU meters, EBU R 128 loudness levelling, case inlay, search, relocator, and mechanic sounds:** `ro0tf1sh`
- **3D cassette engine (translucent shells, tangent tape ribbon, guide rollers, 22 designs, 3D flip & orbit, OBJ export), integrated deck controls, and native Rust + `wgpu` rewrite:** Ismael Aguilera (`iams83`)
