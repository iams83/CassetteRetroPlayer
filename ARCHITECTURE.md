# Arquitectura — Cassette Retro Player (v0.2.0)

Este documento describe la arquitectura técnica de la implementación nativa en **Rust + GPU (`wgpu`)** de **Cassette Retro Player** (`main` / `main_rust`), diseñada como aplicación de escritorio autocontenida, ligera y compatible con bibliotecas existentes `~/.cassettelibrary.json`.

> **Origen del proyecto:** la idea original y la primera versión de Cassette Retro Player fueron escritas por **Ismael Aguilera** (https://sourceforge.net/projects/cassette-retro-player/).

---

## 1. Objetivos y métricas alcanzadas

| Métrica | Versión nativa en Rust (`v0.2.0`) |
| :--- | :--- |
| Arranque en frío | **< 200 ms** |
| Memoria RAM en reposo / biblioteca | **~35 – 75 MB** |
| CPU en reproducción (3D + VU meters + DSP) | **< 1 – 3 %** (0 % en reposo) |
| Renderizado 3D (flip / órbita / carretes) | **60 / 120 FPS en GPU (`wgpu` + MSAA 4×)** |
| Distribución Windows | **1 ejecutable portable de ~17,3 MB (`+crt-static`, sin DLLs externas ni JRE)** |
| Compatibilidad de datos | **100 % compatible con `~/.cassettelibrary.json`** |

---

## 2. Principios arquitectónicos

1. **Estado centralizado y flujo unidireccional (`CassetteRetroApp` + acciones tipadas):** toda interacción de UI (`LibraryUiAction`, `DeckUiAction`, `DesignEditorAction`, `ContentEditorAction`, `CaseOverlayAction`), atajo de teclado, drag & drop o tecla multimedia se despacha desde el bucle central en `app.rs` y envía comandos asíncronos al motor de audio.
2. **Audio en tiempo real estrictamente aislado (*lock-free*):** el callback `cpal` **nunca** realiza E/S de disco, bloqueos ni asignaciones dinámicas; lee muestras `f32` de un ring buffer SPSC (`ringbuf`), ejecuta el procesador analógico `TapeStage` en memoria, mezcla los sonidos mecánicos sintetizados y publica niveles RMS en `LevelMeter` mediante atómicos.
3. **3D procedural en GPU (`wgpu`) con etiquetas Hi-DPI 3×:** el generador `CassetteMesh` construye las 5 arquitecturas de carcasa biselada y mecanismos internos compartiendo el mismo modelo físico para renderizado en tiempo real (3 pasadas de translucidez + MSAA 4×) y exportación Wavefront `.obj`/`.mtl`.
4. **Workspace modular desacoplado:** los crates de dominio (`crp-core`), audio (`crp-audio`) y geometría/etiquetas (`crp-render3d`) son completamente independientes de la ventana (`crp-app`), con tests unitarios headless rápidos (`18` tests en el workspace).

---

## 3. Stack tecnológico (Crates)

| Capa | Crate(s) | Responsabilidad |
| :--- | :--- | :--- |
| **Ventana y UI** | `eframe` + `egui` + `egui-wgpu` | Interfaz multiplataforma, estantería, `DeckPanel`, editores, carátula lado a lado, drag & drop nativo (`winit`) y diálogos. |
| **Gráficos 3D** | `wgpu 24` + `glam` + `bytemuck` | Pipeline 3D nativo (DX12 / Vulkan / Metal) en 3 pasadas de translucidez + MSAA 4× + mipmaps sRGB + filtrado anisotrópico 16×. |
| **Triangulación 2D→3D** | `earcutr` | Triangulación robusta con orientación CCW forzada para carcasas, ventanas y perforaciones pasantes de bobinas y cabrestantes. |
| **Horneado de etiquetas 2D** | `tiny-skia` + `cosmic-text` | Renderizado vectorial a **3× de resolución (`2040×960` Full)** de los **22 diseños** (`CassetteDesign`) con fuentes TrueType del sistema. |
| **Decodificación de audio** | `symphonia` (+ fallback opcional `ffmpeg`) | Decodificación y *seeking* nativo para MP3, FLAC, Ogg Vorbis, AAC/M4A, ALAC, WAV y AIFF, más pipe `ffmpeg` opcional para Opus/WMA/APE/WavPack/MPC. |
| **Salida, DSP y grabación** | `cpal` + `ringbuf` + `TapeStage` | Salida estéreo lock-free, simulación analógica de cinta en tiempo real (Jiles-Atherton 2×, wow/flutter, Dolby NR) y grabación `SYS` (WASAPI loopback) / `MIC` / `S+M` mezclada. |
| **Metadatos y sonoridad** | `lofty` + `ebur128` | Lectura instantánea de tags (ID3/Vorbis/MP4/FLAC) y nivelación EBU R 128 en segundo plano con caché en disco. |
| **Serialización y config** | `serde` + `serde_json` + `toml` + `directories` + `tempfile` | Persistencia atómica de `~/.cassettelibrary.json` y `config.toml`. |
| **Integración SO / Build** | `souvlaki` + `rfd` + `clap` + `winresource` | Teclas multimedia (SMTC / Now Playing / MPRIS), selectores nativos, CLI, icono `.ico` y metadatos PE incrustados en Windows (`+crt-static`). |

---

## 4. Estructura del workspace Cargo

```text
CassetteRetroPlayer/
├── .cargo/config.toml              # +crt-static en Windows MSVC para ejecutable 100 % portable
├── Cargo.toml                      # Workspace raíz (edition = "2024", v0.2.0, LTO thin, strip)
├── ARCHITECTURE.md                 # Este documento
├── LICENSE
├── NOTICE
├── README.md
├── docs/screenshots/               # Capturas reales usadas en README.md
├── assets/                         # Recursos embebidos con include_bytes!
│   ├── icons/cassette.ico          # Icono del ejecutable Windows (via winresource)
│   ├── icons/cassette.png          # Icono de ventana multiplataforma
│   └── audio/button14.wav          # Click mecánico base de teclas
└── crates/
    ├── crp-core/                   # Dominio puro, persistencia, búsqueda, playlists e i18n
    │   └── src/
    │       ├── lib.rs              # Exports + 11 tests unitarios de dominio, estantería, carpetas y JSON
    │       ├── model/
    │       │   ├── cassette.rs     # Cassette, balanceo, cintas vírgenes, overwrite_recording_at, write_protected, primary_artist, shelf_pos/folder_id
    │       │   ├── side.rs         # CassetteSide, mapeo frame↔segundos, auto_write_printed_text
    │       │   ├── track.rs        # TrackMetadata (con clipStartSeconds no destructivo) y Track::Blank
    │       │   ├── design.rs       # 22 CassetteDesign, 5 ShellStyle, 4 LabelShape, next_distinct y randomize_different
    │       │   └── settings.rs     # CassetteLibrary, ShelfFolder, ShelfItem, motor de cascada 2D, carpetas 1 nivel y ordenación
    │       ├── storage/
    │       │   ├── json_library.rs # Lectura/escritura atómica ~/.cassettelibrary.json (folders, folderId, shelfRow/Col, tapeMinutes, writeProtected, clipStartSeconds, blankFrames)
    │       │   └── config.rs       # Preferencias TOML multiplataforma
    │       ├── playlist.rs         # .m3u/.m3u8 (pares Side A/B) y recolección recursiva de carpetas / carpetas de álbumes
    │       ├── search.rs           # Búsqueda sin acentos global, por cinta (FIND) y filtro de galería
    │       ├── relocator.rs        # Localizador de archivos movidos o convertidos
    │       └── i18n.rs             # Traducciones completas EN / DE / ES
    │
    ├── crp-audio/                  # Motor de audio real-time, DSP analógico, loudness y grabación
    │   └── src/
    │       ├── lib.rs              # Exports + 4 tests (MechanicBank, LevelMeter, StereoResampler/soft_clip, TapeStage)
    │       ├── engine.rs           # AudioEngine, cola SPSC lock-free, recorte exacto por clip_start/duration
    │       ├── decoder.rs          # StreamDecoder (Symphonia + fallback ffmpeg) y BlankTapeGenerator
    │       ├── ffmpeg.rs           # Fallback opcional ffmpeg/ffprobe (sin consola en Windows) y transcode WAV→FLAC
    │       ├── tape_stage.rs       # Simulador DSP analógico (Jiles-Atherton 2×, wow/flutter, siseo dinámico, dropouts, crosstalk, Dolby NR)
    │       ├── metadata.rs         # Probe rápido con lofty + Symphonia + ffprobe fallback
    │       ├── mechanic.rs         # Síntesis determinista (Insert, Eject, AutoStop, Reverse, Wind, KeyClick, Reject "meeec")
    │       ├── meter.rs            # LevelMeter lock-free (RMS L/R atómico f32/i16 mono/estéreo, reproducción y grabación)
    │       ├── loudness.rs         # Workers EBU R 128 en segundo plano con caché JSON
    │       └── recorder.rs         # AudioRecorder (SYS, MIC, S+M con reloj real-time, StereoResampler continuo, soft_clip y LevelMeter)
    │
    ├── crp-render3d/               # Geometría 3D procedural, horneado 3× y renderer wgpu
    │   └── src/
    │       ├── lib.rs              # Exports + tests de 22 diseños, agujeros pasantes y export OBJ
    │       ├── mesh/
    │       │   ├── mod.rs          # Vertex3D, Mesh3D, MeshPart, Material3D, DynamicTransform
    │       │   ├── cassette_mesh.rs# Carcasas biseladas, perforaciones pasantes, bobinas, rodillos guía, cinta tangente, 5 tornillos
    │       │   └── obj_export.rs   # Exportación Wavefront .obj / .mtl a escala real (mm)
    │       ├── label/
    │       │   └── mod.rs          # LabelBaker 3× Hi-DPI (22 estilos) + textura de ventana
    │       └── gpu/
    │           ├── renderer.rs     # Pipelines 3 pasadas, MSAA 4×, generador de mipmaps sRGB, sampler anisotrópico 16×
    │           └── shaders/
    │               └── cassette.wgsl # Iluminación estudio 3 puntos, Fresnel, specular y discard de alpha
    │
    └── crp-app/                    # Ejecutable de escritorio
        ├── build.rs                # Incrustación de cassette.ico y metadatos Windows (v0.2.0)
        └── src/
            ├── main.rs             # CLI (clap), título versionado y arranque eframe (wgpu)
            ├── app.rs              # Estado global, despacho de acciones, atajos y ciclo de vida
            ├── media_keys.rs       # Puente souvlaki <-> AudioEngine
            └── ui/
                ├── gpu_bridge.rs   # Caché VRAM acotada, apply_permutation (0 ms al reordenar), aspect ratio exacto y miniaturas 880×560
                ├── library_view.rs # Estantería 2D con arrastre/cascada animada, filas arriba/abajo, carpetas 1 nivel estilo iPhone, filtro, Sort y List
                ├── deck_panel.rs   # Panel frontal escalable: VU, contador rodante, display, interruptores DSP, transporte y REC (hold 1s)
                ├── case_overlay.rs # Carátula J-card lado a lado junto al cassette 3D con salto directo a pista
                ├── search_modal.rs # Modal FIND acotado a la cinta abierta
                ├── design_editor.rs# Editor 3D orbital, 22 diseños, Randomize, traslucidez 0–100%, rotación animada Side A/B y export OBJ
                └── content_editor.rs# Editor por caras, botones por fila, drag & drop por cara y pestaña write-protect
```

---

## 5. Modelo de concurrencia y flujo de datos

```mermaid
flowchart LR
    subgraph UI["Hilo Principal (eframe / wgpu — 60 FPS bajo demanda)"]
        State["CassetteRetroApp"]
        Views["Library / Player / DeckPanel / Editors"]
        GPU["GpuCassetteBridge (wgpu)"]
        Views --> State
        State --> GPU
    end

    subgraph DecThread["Hilo Decodificador"]
        Dec["StreamDecoder (Symphonia / ffmpeg) + Clip Slicer"]
    end

    subgraph RT["Callback Real-Time Audio (cpal)"]
        Tape["TapeStage DSP (2x Jiles-Atherton + Dolby NR)"]
        Mix["Mixer (Music + MechanicSounds + Reject + Gain)"]
        Meter["Atomic LevelMeter (L/R RMS)"]
        Tape --> Mix --> Meter
    end

    subgraph BG["Workers en Segundo Plano"]
        Loud["EBU R 128 Pool"]
        MK["Souvlaki Media Keys"]
        Rec["AudioRecorder (SYS / MIC / S+M Clock-Paced Mixer + LevelMeter)"]
    end

    State -- "AudioCommand (crossbeam)" --> Dec
    State -- "Params / TapeStage / Sounds (atomics)" --> RT
    Dec -- "PCM f32 (SPSC RingBuf)" --> Tape
    Meter -. "Atomic load (0 locks)" .-> Views
    Rec -. "Live VU L/R during REC" .-> Views
    Dec -- "AudioEvent (Progress, TrackFinished)" --> State
    Loud -- "Gain dB" --> State
    MK -- "MediaKeyAction" --> State
    Rec -- "WAV / FLAC take" --> State
```

---

## 6. Subsistemas destacados

### 6.1 Esquema `~/.cassettelibrary.json` y sobrescritura no destructiva

El formato JSON mantiene compatibilidad total con bibliotecas anteriores y añade campos opcionales que se omiten cuando toman su valor por defecto:
- `design.caseTranslucency` (`Option<f32>`): traslucidez personalizada `0.0..1.0` de la carcasa.
- `tapeMinutes` (`Option<u32>`): duración fija (`46`, `60`, `90`, `120`) en cintas vírgenes.
- `writeProtected` (`Option<bool>`): estado de la pestaña de solo lectura (por defecto `true` en cintas musicales, `false` en cintas vírgenes).
- `shelfRow` / `shelfCol` (`Option<usize>`): coordenadas explícitas `(fila, columna)` en la rejilla espacial de la galería (omitidas en modo compacto).
- `folders` (en el directorio raíz) y `folderId` (en cada cinta): carpetas de un único nivel (sin anidamiento por diseño de tipos), manteniendo `cassettes` plano para preservar compatibilidad total con búsqueda, relocator, EBU R 128 y clientes Java anteriores.
- `track.clipStartSeconds` (`f64`, omitido si `0.0`): desplazamiento inicial dentro del archivo de audio original para segmentos partidos al grabar encima en mitad de una pista.
- `{ "blankFrames": N }`: huecos interiores de cinta en blanco cuando una grabación se realiza dejando cinta virgen por delante.

Cuando se graba sobre una cinta (`Cassette::overwrite_recording_at`), la línea temporal del lado se recompone recortando o partiendo únicamente los descriptores afectados (`clipStartSeconds` y `trackLength`), sin modificar jamás los archivos de audio originales en disco.

### 6.2 Simulador DSP analógico (`crp-audio::tape_stage`)

Procesa cada frame estéreo `f32` en el callback de salida con cero asignaciones:
1. Sobremuestreo 2× (FIR *half-band* simétrico de 47 taps) → *high-shelf* de pre-énfasis (3,8 kHz) → modelo magnético de Jiles-Atherton + Langevin resuelto con RK2 y ganancia autocalibrada a 1 kHz → de-énfasis → submuestreo 2×.
2. Ecualización de cabezal: *head bump* (+1,6 dB a 90 Hz), filtro sub-rumble (28 Hz) y paso-bajo según formulación (`I`: 13,5 kHz, `II`: 16 kHz, `IV`: 19 kHz).
3. Transporte: *wow & flutter* periódico + ruido filtrado en anillo de retardo fraccional Catmull-Rom de 4 puntos + deriva de azimut estéreo.
4. Siseo rosa/brillante modulado por envolvente, micro-dropouts estocásticos, diafonía (-42 dB) y filtro Dolby NR (-10 dB por encima de 1,5 kHz), con *crossfade* de 30 ms y *bypass bit-perfect* al desconectarse.

### 6.3 Pipeline 3D GPU (`crp-render3d`)

- **3 pasadas en `wgpu` con MSAA 4×:** `Pass 0` (pared trasera translúcida), `Pass 1` (geometría opaca, mecanismos, etiquetas y tornillos) y `Pass 2` (carcasa frontal translúcida + cristal con escala `0 · 50 · 100`).
- **Nitidez de etiquetas:** horneado vectorial + tipografía TrueType a `3×` (`2040×960` para `LabelShape::Full`), cadena completa de mipmaps sRGB calculados en espacio lineal y sampler anisotrópico `16×`.
- **Relación de aspecto exacta:** `fit_render_dimensions` escala uniformemente los objetivos de render cuando superan `2560 px`, evitando cualquier deformación al maximizar en monitores QHD/4K/HiDPI.

### 6.4 Estantería espacial, carpetas de un nivel y mezclador `S+M`

- **Motor de estantería (`ShelfItem`, `simulate_shelf_move`, `simulate_shelf_insert`):** unifica cintas sueltas y carpetas como elementos top-level en una rejilla de `cols` columnas con huecos libres, inserción por encima de la fila 0 (barra flotante alineada por columnas) o por debajo de la última fila, y desplazamiento en cascada hacia el hueco libre más cercano con animación interpolada en tiempo real. Al confirmar cualquier reordenación o agrupación, `GpuCassetteBridge::apply_permutation` remapea las miniaturas en VRAM con latencia cero.
- **Carpetas de un nivel estilo iPhone:** zona central de tarjeta para crear carpeta (heredando el artista en común mediante `Cassette::primary_artist` / `common_artist_name`) o añadir a una existente, bordes exteriores para desplazar en cascada, modal flotante sin solapamiento de fondo oscuro (`4` franjas exteriores), renombrado en línea, `Sort` interno, arrastre hacia fuera devolviendo la cinta a la estantería e importación automática de *carpeta de carpetas de álbumes* como `ShelfFolder`.
- **Grabación dual `S+M` y VU en directo:** `AudioRecorder::start_dual_mixed` sincroniza ambos streams (`SYS` loopback WASAPI + `MIC`) mediante un hilo mezclador gobernado por reloj real (`Instant`, *pre-roll* de 35 ms y control de deriva > 160 ms), `StereoResampler` con continuidad de fase entre callbacks y limitador suave `soft_clip`, alimentando directamente el `LevelMeter` mostrado en las agujas VU L / VU R mientras `REC` está activo.

---

## 7. Verificación y pruebas

El workspace cuenta con **18 tests unitarios** ejecutables sin entorno gráfico (`cargo test --workspace`):
- **`crp-core` (11 tests):** balanceo de caras y conservación de tiempo al voltear, *round-trip* JSON y compatibilidad con bibliotecas reales, búsqueda sin acentos global y acotada por cinta, cobertura de los 22 diseños sin repetición (`next_distinct`), `randomize_different`, ordenación alfabética preservando índice activo, cintas vírgenes (`tapeMinutes` + `writeProtected`), sobrescritura no destructiva (`overwrite_recording_at` + persistencia de `clipStartSeconds` y `blankFrames`), recolocación espacial en cascada (huecos, filas arriba/abajo, reducción de columnas) y ciclo completo de carpetas de un nivel (creación con artista común, renombrado, ordenación interna, extracción, desagrupado, importación y persistencia JSON).
- **`crp-audio` (4 tests):** síntesis de los 7 sonidos de `MechanicBank` (incluyendo `Reject`), cálculo de dBFS en `LevelMeter` (estéreo `f32` y mono `i16`), exactitud de frecuencia de `StereoResampler` + cotas de `soft_clip`, y validación de *bypass bit-perfect*, atenuación de siseo con Dolby NR y estabilidad numérica de `TapeStage` en Tipos I, II y IV.
- **`crp-render3d` (3 tests):** construcción sin NaN de los 22 diseños y 5 carcasas, prueba geométrica de perforaciones pasantes abiertas al 0 % y 70 % de traslucidez, y horneado 3× de todas las etiquetas + exportación `.obj`/`.mtl`.
