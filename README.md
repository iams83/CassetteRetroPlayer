# Cassette Retro Player (Rust)

**Your music as mixtapes, on a tape deck that behaves like one — reimagined as a native, lightweight Rust + GPU desktop application.**

This branch (`main_rust`) starts a clean-slate Rust rewrite of **Cassette Retro Player** focused on instant startup, minimal RAM/CPU footprint, GPU-accelerated 3D cassettes, native multi-format audio playback without external dependencies, and full compatibility with existing `~/.cassettelibrary.json` libraries from the Java version (`main_java`).

## Documentation

- [ARCHITECTURE.md](ARCHITECTURE.md) — System architecture, Cargo workspace layout, crates selection, GPU 3D pipeline, real-time audio engine, JSON schema compatibility, and phased roadmap.

## License & Credits

- Licensed under the **Apache License, Version 2.0**. See [LICENSE](LICENSE) and [NOTICE](NOTICE).
- Original idea, first version, cassette designs, and artwork: **Ismael Aguilera** (`iams83`) — https://sourceforge.net/projects/cassette-retro-player/.
- Tape deck panel, VU meters, loudness levelling, cassette case view, search, relocator, mechanic sounds, and enhancements: **ro0tf1sh** (`cassette-retro-player`).
