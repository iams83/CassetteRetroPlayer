# Cassette Retro Player (Rust)

**Your music as mixtapes, on a tape deck that behaves like one — reimagined as a native, lightweight Rust + GPU desktop application.**

This branch (`main_rust`) implements **Cassette Retro Player** in pure Rust with GPU-accelerated 3D cassettes (`wgpu`), native multi-format audio playback (`symphonia` + `cpal`, no external `ffmpeg` required), EBU R 128 loudness levelling (`ebur128`), synthesized deck mechanism sounds, cross-platform OS media keys (`souvlaki`), and **100% compatibility** with existing `~/.cassettelibrary.json` libraries from the Java version (`main_java`).

## Features

- **Native multi-format playback (+ optional `ffmpeg` fallback):** MP3, FLAC, Ogg Vorbis, M4A/AAC, ALAC, WAV, AIFF decoded natively in pure Rust with instant seeking — plus seamless fallback to `ffmpeg`/`ffprobe` (if present on `PATH`) for Opus, WMA, APE, WavPack, Musepack, and HE-AAC.
- **GPU-accelerated 3D cassettes (`wgpu`):** 5 physical beveled shell architectures (`STANDARD`, `WIDE_WINDOW`, `OVAL_WINDOW`, `CRYSTAL_CLEAR`, `SMOKED_CLEAR`), 12 label designs baked to RGBA textures (`tiny-skia` + `cosmic-text`), spinning toothed spools & bottom guide rollers, dynamic wound magnetic tape packs & running tape ribbon, 180° left-to-right 3D flip animation, interactive 3D orbit editor, and Wavefront `.obj` / `.mtl` export.
- **Brushed-metal front tape deck:** Dual warm-backlit glass analog VU meters with needle physics & peak LEDs, 3-digit mechanical tape counter with `RESET` and `MEM` (*memory stop*), elapsed & remaining time, `AUTO REV` (`OFF` / `ONCE` / `LOOP`), Track Search (`|<<` / `>>|`), vertical volume fader, and tactile transport keys.
- **Cassette case view (`I` / `LIST`):** Opened jewel-case inlay card with clickable Side A & Side B tracklists.
- **Global search (`Ctrl+F`):** Accent-insensitive instant search across artist, title, album, filename, and cassette name.
- **Scrollable shelf & playlists:** `Ctrl` + mouse wheel column adjustment (2–10), native drag & drop of audio files and `.m3u` / `.m3u8` playlists (including paired `... Side A / Side B` playlists).
- **Missing files relocator:** Relinks moved or converted audio files across all cassettes.
- **EBU R 128 loudness levelling & Recording (`REC`):** Background pure-Rust loudness scan with disk cache; native system audio loopback (WASAPI loopback on Windows) and microphone recording via `cpal` (auto-transcodes to lossless FLAC if `ffmpeg` is available, else lossless WAV).
- **OS Media Keys:** Native Windows SMTC, macOS Now Playing, and Linux MPRIS via `souvlaki`.

## Build and Run

Requires the Rust toolchain (`rustup` / `cargo`).

```bash
# Run in release mode (recommended for full GPU + audio performance)
cargo run --release

# Build standalone optimized executable
cargo build --release
# Output: target/release/cassette-retro-player.exe (Windows)

# Run workspace unit tests
cargo test --workspace
```

## Keyboard Shortcuts

| Key | Action |
|---|---|
| `Space` | Play / Stop |
| `←` `→` | Rewind / Fast forward |
| `Page Up` `Page Down` | Track search back / forward |
| `Ctrl+F` | Find a track across all cassettes |
| `I` / `Insert` | Open or close the cassette case tracklist |
| `R` | Start / stop recording |
| `0` | Reset tape counter |
| `Esc` / `Backspace` | Stop, then eject to the shelf |

## CLI Options

```bash
cassette-retro-player --help
```

- `--lang <en|de|es>` (`CASSETTE_LANGUAGE`)
- `--mechanic-volume <0..100>` (`CASSETTE_MECHANIC_VOLUME`)
- `--record-folder <PATH>` (`CASSETTE_RECORD_FOLDER`)
- `--record-max-minutes <N>` (`CASSETTE_RECORD_MAXMINUTES`)
- `--no-media-keys`
- `--silent`

## Documentation

- [ARCHITECTURE.md](ARCHITECTURE.md) — System architecture, Cargo workspace layout, crates selection, GPU 3D pipeline, real-time audio engine, JSON schema compatibility, and roadmap.

## License & Credits

- Licensed under the **Apache License, Version 2.0**. See [LICENSE](LICENSE) and [NOTICE](NOTICE).
- Original idea, first version, cassette designs, and artwork: **Ismael Aguilera** (`iams83`) — https://sourceforge.net/projects/cassette-retro-player/.
- Tape deck panel, VU meters, loudness levelling, cassette case view, search, relocator, mechanic sounds, and enhancements: **ro0tf1sh** (`cassette-retro-player`).
- 3D cassette engine (translucent shells, internal guide rollers, tangent tape ribbon, 180° 3D flip, interactive 3D orbit, Wavefront `.obj`/`.mtl` export, adjustable shell translucency), integrated volume fader & transport bay, and native Rust + GPU (`wgpu`) / multi-format audio rewrite: **Ismael Aguilera** (`iams83`).
