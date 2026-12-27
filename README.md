# Cassette Retro Player

**Your music as mixtapes, on a tape deck that behaves like one.**

Drag a handful of songs or playlists into the window and you get a cassette with two sides, a customizable label, and a tape that remembers where you stopped.

## Features

- **Play modern audio formats:** Native MP3 playback plus Opus, FLAC, M4A/AAC, Ogg Vorbis, WAV and more via `ffmpeg` / `ffprobe`. Dragging `.m3u` / `.m3u8` playlists creates cassettes, and paired *"… Side A / … Side B"* playlists become one tape.
- **Full front tape deck:** Mechanical 3-digit tape counter with `RESET` and `MEM` (*memory stop*), elapsed & remaining time, stereo analog **VU meters**, track display, **Auto Reverse** (`OFF` / `ONCE` / `LOOP`), and **Track Search** (`<<` / `>>`).
- **Cassette case view:** Toggle the opened inlay card (`LIST` or key `I`) to see the full track list of both sides.
- **Same loudness (EBU R 128):** Background loudness measurement via `ffmpeg` keeps quiet and loud tracks balanced without clipping.
- **Global search (`Ctrl+F`):** Search artist, title, album, or cassette across the entire shelf and jump straight to the track.
- **Scrollable shelf:** Fixed readable cassette size with vertical scroll and `Ctrl` + mouse wheel column adjustment.
- **Synthesized mechanism noises:** Subtle insert, eject, auto-stop, reverse and motor winding sounds (toggleable).
- **Missing files relocator:** Right-click on the shelf → *"Find missing files..."* to relink moved or converted files across all cassettes; missing tracks keep their place and are skipped cleanly.
- **Recording (`REC`):** Record system audio or microphone to FLAC (requires `ffmpeg`; automatic source detection uses PulseAudio/PipeWire `pactl` on Linux, or custom `-Dcassette.record.input="..."` on Windows).
- **Desktop media keys (Linux):** Optional MPRIS bridge over D-Bus (`python3` + `python3-gi`).
- **Optional Tape Machine remote:** Controls an external tape simulation (`band-an`/`band-aus`, configured with `-Dcassette.tapemachine=<folder>`).
- **Fast, safe library storage:** `~/.cassettelibrary.json` caches track metadata for fast startup and saves atomically. *(Note: libraries written in the new cached format cannot be read back by the original 0.1.2 release.)*

## Requirements

- **JDK 21+** and **Apache Maven** (along with sibling project [IamdUI](https://github.com/iams83/IamdUI) installed in your local Maven repository).
- Optional: `ffmpeg` and `ffprobe` on `PATH` (or via `-Dcassette.ffmpeg=<path>` / `-Dcassette.ffprobe=<path>`) for non-MP3 formats, loudness levelling, and recording.
- Optional (Linux): `python3-gi` for MPRIS media keys, `pactl` for automatic recording source detection.

## Build and Run

```bat
:: From a folder containing both IamdUI and CassetteRetroPlayer:
build.bat
```

Or with Maven directly:

```bash
mvn clean package
java -jar target/CassetteRetroPlayer-0.1.2.jar
```

On Windows, Maven also produces a GUI wrapper executable at `target/CassetteRetroPlayer-0.1.2.exe`.

## Keyboard Shortcuts

| Key | Action |
|---|---|
| `Space` | Play / Stop |
| `←` `→` | Rewind / Fast forward |
| `Page Up` `Page Down` | Track search back / forward |
| `Ctrl+F` | Find a track across all cassettes |
| `I` / `Insert` | Open or close the cassette case |
| `R` | Start / stop recording |
| `0` | Reset tape counter |
| `Esc` / `Backspace` | Stop, then return to the shelf |

## JVM Settings

| Property | Description |
|---|---|
| `-Dcassette.language=en` or `de` | UI language (`en` / `de`, defaults to system locale) |
| `-Dcassette.mechanic.volume=<0..100>` | Mechanism & key-click volume percentage (default `22`) |
| `-Dcassette.ffmpeg=<path>`, `-Dcassette.ffprobe=<path>` | Custom `ffmpeg` / `ffprobe` executables |
| `-Dcassette.record.folder=<folder>` | Folder for recordings (default `~/Cassette recordings`) |
| `-Dcassette.record.source=<name>` | PulseAudio/PipeWire source name (Linux) |
| `-Dcassette.record.input="<args>"` | Custom `ffmpeg` input arguments (e.g. `-f dshow -i audio=<device>` on Windows) |
| `-Dcassette.record.maxminutes=<n>` | Automatic recording stop limit (default `60`) |
| `-Dcassette.mediakeys=off` | Disable MPRIS desktop media bridge |
| `-Dcassette.tapemachine=<folder>` | External tape simulation scripts folder |

## Credits and License

- Original program, cassette designs, and artwork: **Ismael Aguilera** (`iams83`).
- Tape deck front panel, VU meters, modern audio formats (`ffmpeg`), playlists, loudness levelling, cassette case view, global search, missing-file relocator, recording, mechanic sounds, MPRIS media keys, scrollable shelf, German translation, and multiple bug fixes: originally developed by **ro0tf1sh** in the [cassette-retro-player](https://github.com/ro0tf1sh/cassette-retro-player) fork.
- Licensed under the **Apache License, Version 2.0**. See [LICENSE](LICENSE) and [NOTICE](NOTICE).
