# Arquitectura — Cassette Retro Player (Rust)

Este documento define la arquitectura técnica de la reescritura nativa en **Rust** de **Cassette Retro Player** (rama `main_rust`), partiendo de un historial limpio y manteniendo compatibilidad funcional y de datos con la versión Java (`main_java`).

> **Origen del proyecto:** la idea original y la primera versión de Cassette Retro Player fueron escritas por **Ismael Aguilera** (https://sourceforge.net/projects/cassette-retro-player/).

---

## 1. Objetivos y metas de rendimiento

El motivo principal de la migración a Rust es transformar la aplicación en un reproductor de escritorio **instantáneo, fluido y con mínima carga del sistema**, eliminando el overhead de la JVM/Swing, la rasterización 3D por CPU y la dependencia obligatoria de subprocesos externos (`ffmpeg`, `ffprobe`, `python3`).

| Métrica | Referencia Java 21 + Swing | Objetivo Rust nativo |
| :--- | :--- | :--- |
| Arranque en frío | ~1,2 – 2,5 s | **< 200 ms** |
| Memoria RAM en reposo / biblioteca | ~180 – 350+ MB | **30 – 70 MB** |
| CPU en reproducción (carretes + VU meters) | ~5 – 15 % (picos altos en flip 3D) | **< 1 – 3 %** |
| Fluidez de animación (flip 3D / órbita / scroll) | 30–60 FPS en CPU | **60 / 120 FPS en GPU** |
| Distribución | JAR + JRE 21 + `ffmpeg` | **1 ejecutable autocontenido (~10–18 MB)** |
| Compatibilidad de datos | `~/.cassettelibrary.json` | **100 % lectura y escritura compatible** |

---

## 2. Principios arquitectónicos

La versión Java sigue un patrón clásico de Swing basado en grafos mutables de `Listener` y repintado por CPU. En Rust, trasladar ese patrón 1:1 generaría fricción innecesaria (`Rc<RefCell<...>>`, acoplamiento UI–audio). Por ello, la arquitectura adopta cuatro principios:

1. **Estado centralizado y flujo unidireccional (`AppState` + `Action`):** toda interacción de UI, atajo de teclado, drag & drop o tecla multimedia emite un comando `Action`. Un despachador central actualiza el estado y envía mensajes al motor de audio por canales sin bloqueos.
2. **Audio en tiempo real estrictamente aislado (lock-free):** el callback de salida (`cpal`) **nunca** realiza E/S de disco, asignaciones de memoria (`malloc`), ni toma mutexes pesados. Lee muestras de un ring buffer alimentado por un hilo decodificador y mezcla sonidos mecánicos sintetizados en memoria.
3. **3D en GPU (`wgpu`) con geometría compartida:** el mismo modelo físico `CassetteMesh3D` (5 arquitecturas de carcasa, mecanismos internos, cinta dinámica y exportación `.obj/.mtl`) se renderiza en GPU con shaders WGSL en 3 pasadas de translucidez + MSAA 4×, eliminando los buffers 2× de ~35–40 MB por cassette en RAM.
4. **Núcleo desacoplado en workspace Cargo:** la lógica de dominio, serialización, audio y generación 3D viven en crates independientes de la ventana/UI, permitiendo tests unitarios rápidos sin necesidad de entorno gráfico ni tarjeta de sonido.

---

## 3. Stack tecnológico (Crates)

| Capa | Crate(s) | Responsabilidad |
| :--- | :--- | :--- |
| **Ventana y UI** | `eframe` + `egui` | Ventana multiplataforma, estantería, `DeckPanel`, editores, menús contextuales, drag & drop nativo (`winit`) y diálogos rápidos. |
| **Gráficos 3D** | `wgpu` + `glam` + `bytemuck` | Pipeline 3D nativo (DX12/Vulkan/Metal) integrado en `eframe` mediante `egui_wgpu::Callback`, matrices 4×4 y buffers de vértices. |
| **Triangulación 2D→3D** | `earcutr` | Equivalente directo de `earcut4j.Earcut` para las carcasas con ventanas y huecos de tornillos/carretes. |
| **Horneado de etiquetas 2D** | `tiny-skia` + `cosmic-text` + `fontdb` | Renderizado vectorial de los 12 diseños de etiqueta (`CassetteDesign`) y tipografías instaladas en el sistema hacia texturas RGBA en GPU. |
| **Decodificación de audio** | `symphonia` (mp3, flac, ogg, vorbis, aac, alac, wav, isomp4, mkv) + `opus` (si aplica) | Decodificación y *seeking* nativo en puro Rust sin lanzar `ffmpeg`/`ffprobe`. |
| **Salida y resampling** | `cpal` + `ringbuf` + `rubato` | Salida de baja latencia (WASAPI / CoreAudio / ALSA-PipeWire), cola SPSC lock-free y remuestreo de alta calidad cuando la tasa no coincide con el dispositivo. |
| **Metadatos y tags** | `lofty` | Lectura rápida de ID3v1/v2, Vorbis Comments, MP4/M4A, FLAC y duración/bitrate/canales (reemplaza `jaudiotagger` y `ffprobe`). |
| **Loudness EBU R 128** | `ebur128` | Medición de sonoridad integrada y *true peak* en segundo plano en puro Rust (reemplaza workers `ffmpeg`). |
| **Serialización y config** | `serde` + `serde_json` + `toml` + `directories` + `tempfile` | Lectura/escritura atómica de `~/.cassettelibrary.json` y configuración persistente multiplataforma. |
| **Teclas multimedia SO** | `souvlaki` | Integración nativa con Windows SMTC, macOS Now Playing y Linux MPRIS (reemplaza `MediaKeys.java` + `mpris.py`). |
| **Diálogos nativos / CLI** | `rfd` + `clap` + `tracing` | Selector nativo de archivos/carpetas (relocator, export `.obj`), flags CLI y logging estructurado. |

> **Nota sobre WebViews (Tauri/Electron):** se descartan expresamente porque el proceso de WebView2/Chromium añade 120–200 MB de RAM base, anulando la ventaja de consumo respecto a la JVM.

---

## 4. Estructura del workspace Cargo

```text
CassetteRetroPlayer/
├── Cargo.toml                      # Workspace raíz (edition = "2024", perfil release con LTO)
├── ARCHITECTURE.md                 # Este documento
├── LICENSE
├── NOTICE
├── README.md
├── assets/                         # Recursos embebidos (include_bytes!)
│   ├── icons/cassette.ico          # Icono de ventana / ejecutable Windows
│   ├── audio/button14.wav          # Click mecánico de botones de transporte
│   └── audio/brownnoise.mp3        # Ruido base para cinta en blanco (o generado en PCM)
└── crates/
    ├── crp-core/                   # Dominio puro, sin UI ni audio ni GPU
    │   └── src/
    │       ├── lib.rs
    │       ├── model/
    │       │   ├── cassette.rs     # Cassette, Side (A/B), progreso, posición de cinta
    │       │   ├── side.rs         # CassetteSide, lista de pistas, silencios/cinta en blanco
    │       │   ├── track.rs        # TrackMetadata (equivalente a MP3CachedData), duración/frames
    │       │   ├── design.rs       # 12 CassetteDesign, 5 ShellStyle, 4 LabelShape, colores
    │       │   ├── library.rs      # CassetteLibrary (colección + índice actual)
    │       │   ├── settings.rs     # DeckSettings (AutoReverse, TapeType, Dolby, Levelling, MemStop...)
    │       │   └── player_state.rs # TransportStatus (Menu, Stop, Rwnd, Play, Ffwd), pausa, volumen
    │       ├── storage/
    │       │   ├── json_library.rs # Compatibilidad exacta ~/.cassettelibrary.json + guardado atómico
    │       │   └── config.rs       # Preferencias y opciones CLI/env
    │       ├── playlist.rs         # Lectura .m3u/.m3u8 y emparejamiento "... Side A / Side B"
    │       ├── search.rs           # TrackSearch (búsqueda global por artista/título/álbum/cassette)
    │       ├── relocator.rs        # Relocator de archivos movidos o convertidos
    │       └── i18n.rs             # Textos EN / DE / ES
    │
    ├── crp-audio/                  # Motor de audio real-time y procesamiento en segundo plano
    │   └── src/
    │       ├── lib.rs
    │       ├── engine.rs           # AudioEngine: API por comandos + eventos hacia la UI
    │       ├── decoder.rs          # StreamDecoder sobre Symphonia + prefetch de siguiente pista
    │       ├── metadata.rs         # Extracción rápida de tags con lofty (y fallback symphonia)
    │       ├── output.rs           # Callback cpal + mezclador (música + ruidos + ganancia)
    │       ├── mechanic.rs         # Síntesis PCM determinista (INSERT, EJECT, AUTO_STOP, REVERSE, WIND, CLICK)
    │       ├── meter.rs            # LevelMeter lock-free (AtomicU32 RMS L/R + timestamp)
    │       ├── loudness.rs         # Pool de workers ebur128 + caché de ganancia por archivo
    │       ├── recorder.rs         # Grabación REC (cpal loopback/mic o ffmpeg opcional a FLAC)
    │       └── tapemachine.rs      # Integración opcional con scripts externos band-an / band-aus
    │
    ├── crp-render3d/               # Geometría 3D, horneado de etiquetas y renderer wgpu
    │   └── src/
    │       ├── lib.rs
    │       ├── mesh/
    │       │   ├── mod.rs          # Vertex3D, MeshPart, Material3D
    │       │   ├── cassette_mesh.rs# Generador procedural exacto (carcasas, bobinas, rodelas, cinta)
    │       │   └── obj_export.rs   # Exportación Wavefront .obj / .mtl (escala física mm)
    │       ├── label/
    │       │   ├── mod.rs          # Baking a textura RGBA vía tiny-skia + cosmic-text
    │       │   ├── presets.rs      # Los 12 estilos (BASIC..PANORAMA_80)
    │       │   └── fonts.rs        # Caché compartida de fontdb (fuentes del sistema)
    │       └── gpu/
    │           ├── pipeline.rs     # Pipelines wgpu (Pass 0 back-wall, Pass 1 opaque, Pass 2 translucent)
    │           ├── resources.rs    # Caché de mallas en VRAM + texturas de etiquetas + thumbnails
    │           ├── renderer.rs     # Render al viewport del reproductor, flip 3D y órbita del editor
    │           └── shaders/
    │               └── cassette.wgsl # Iluminación estudio 3 puntos + Fresnel + specular + alpha
    │
    └── crp-app/                    # Binario ejecutable (eframe + integración SO)
        └── src/
            ├── main.rs             # CLI (clap), logging, carga inicial y arranque eframe
            ├── app.rs              # AppState, bucle de actualización, despachador de Action
            ├── keymap.rs           # Atajos (Space, ←/→, PgUp/PgDn, Ctrl+F, I, R, 0, Esc)
            ├── media_keys.rs       # Puente souvlaki <-> Action
            └── ui/
                ├── mod.rs
                ├── theme.rs        # Paleta retro, fondo cepillado, estilos egui
                ├── library_view.rs # Estantería scrollable, Ctrl+rueda columnas, hover, D&D
                ├── player_view.rs  # Vista de cassette 3D en deck + flip 180° + rueda volumen
                ├── deck_panel.rs   # Panel frontal (1034×196 escalable): VU, contador, transporte, fader
                ├── case_overlay.rs # Carátula abierta con lista completa Side A / Side B
                ├── search_modal.rs # Búsqueda global (Ctrl+F)
                ├── design_editor.rs# Editor visual con órbita 3D interactiva y export .obj
                └── content_editor.rs# Editor de pistas, cabeceras/textos y drag & drop por cara
```

---

## 5. Modelo de concurrencia y flujo de datos

```mermaid
flowchart LR
    subgraph UI["Hilo Principal (eframe / wgpu — 60 FPS)"]
        State["AppState + Action Dispatcher"]
        Views["Library / Player / DeckPanel / Editors"]
        GPU["wgpu CassetteRenderer"]
        Views --> State
        State --> GPU
    end

    subgraph AudioCtrl["Hilo Decodificador / Prefetch"]
        Dec["Symphonia Decoder + Rubato"]
        Prefetch["Next Track Pre-loader"]
        Dec --> Prefetch
    end

    subgraph RT["Hilo Real-Time Audio (cpal callback)"]
        Mix["Mixer (Music + BlankNoise + MechanicSounds + Gain)"]
        Meter["Atomic LevelMeter (L/R RMS)"]
        Mix --> Meter
    end

    subgraph BG["Workers en Segundo Plano"]
        Loud["EBU R 128 Pool"]
        Meta["Lofty Tag Scanner"]
        MK["Souvlaki Media Keys"]
        Rec["Recorder (REC)"]
    end

    State -- "AudioCommand (crossbeam)" --> Dec
    State -- "TriggerSound / Gain (atomic/queue)" --> Mix
    Dec -- "PCM f32 (SPSC RingBuf)" --> Mix
    Meter -. "Atomic load (0 locks)" .-> Views
    Dec -- "AudioEvent (position, track_end)" --> State
    Loud -- "Gain dB result" --> State
    Meta -- "TrackMetadata" --> State
    MK -- "Media Action" --> State
```

**Reglas clave de concurrencia:**
- El hilo de UI **nunca** bloquea esperando disco, decodificación ni lectura de tags.
- El `LevelMeter` publica los niveles `L/R` y la marca temporal usando `AtomicU32` (bits de `f32`) / `AtomicU64`; la UI lee a 60 FPS con coste prácticamente nulo y aplica la inercia física de aguja (`NEEDLE_SECONDS = 0.075`, `0 VU = -11 dBFS`).
- Cuando el deck está en reposo (`STOP` o `MENU`) y no hay animaciones activas (flip 3D, agujas volviendo a reposo), `eframe` **no** solicita repintado continuo (`repaint` solo bajo evento), dejando el uso de CPU en ~0 %.

---

## 6. Diseño detallado de subsistemas

### 6.1 Compatibilidad exacta con `~/.cassettelibrary.json`

La aplicación Rust leerá y escribirá el mismo fichero `~/.cassettelibrary.json` que la versión Java para permitir transición transparente entre ambas versiones.

**Estructura JSON preservada:**
```json
[
  {
    "name": "default",
    "cassettes": [
      {
        "design": {
          "type": "CHROME_90",
          "headerFontFamily": "Arial",
          "bodyTextFontFamily": "Arial",
          "caseColor": "#202226",
          "labelColor": ["#E8901C", "#FFFFFF"],
          "spoolColor": "#EAEAEA",
          "textColor": "#111111"
        },
        "status": {
          "side": "A",
          "progress": 0.42
        },
        "sideA": {
          "headerLine": "Mixtape 90",
          "bodyText": "Track 1 - Track 2",
          "tracks": [
            {
              "file": "C:\\Music\\song.flac",
              "artist": "Artist",
              "album": "Album",
              "year": "1994",
              "title": "Song",
              "bitrate": "Lossless",
              "channels": "Stereo",
              "trackLength": 214.5,
              "totalFrameCount": 8210
            }
          ]
        },
        "sideB": { "headerLine": "", "bodyText": "", "tracks": [] }
      }
    ]
  }
]
```

**Garantías de seguridad y migración heredadas:**
- **Soporte dual en `tracks`:** deserializador `serde(untagged)` que acepta tanto objetos con caché completa (`TrackCachedData`) como rutas planas (`String`) heredadas de la v0.1.2.
- **Tolerancia a tipos de diseño desconocidos:** fallback seguro a `BASIC` con advertencia si el JSON contiene un valor no reconocido.
- **Guardado seguro:**
  1. No reescribe el archivo si el contenido serializado no ha cambiado.
  2. Comprueba `mtime` + longitud del archivo original; si otro proceso modificó `~/.cassettelibrary.json`, escribe en una copia `.player-YYYYMMDD-HHMMSS` y avisa al usuario.
  3. Si hubo errores parciales al leer, crea respaldo `.unreadable-YYYYMMDD-HHMMSS` antes de guardar.
  4. Escribe en un archivo temporal en el mismo directorio (`tempfile`) y reemplaza atómicamente (`persist`).

### 6.2 Configuración persistente y opciones CLI

En lugar de `java.util.prefs.Preferences` (registro de Windows / XML en Linux) y propiedades `-Dcassette.*`, `crp-core::storage::config` usa:
- **Archivo de preferencias:** `config.toml` en la ruta estándar del SO (`directories::ProjectDirs`: `%APPDATA%\CassetteRetroPlayer\config.toml` en Windows, `~/.config/cassette-retro-player/config.toml` en Linux).
- **Campos persistidos:** `auto_reverse` (`Off` | `Once` | `Loop`), `tape_type` (`Conf` | `I` | `II` | `IV`), `mechanic_sounds`, `dolby`, `levelling`, `memory_stop`, `record_microphone`, `library_columns` (2..10, defecto 4), `language` (`auto` | `en` | `de` | `es`), `mechanic_volume` (0..100, defecto 22), `master_volume` (0..100).
- **Overrides por CLI (`clap`) y variables de entorno (`CASSETTE_*`):** `--lang`, `--mechanic-volume`, `--record-folder`, `--record-device`, `--record-max-minutes`, `--no-media-keys`, `--tapemachine <dir>`, `--silent` (útil para tests).

### 6.3 Motor de audio (`crp-audio`)

1. **Unidad temporal de cinta unificada:** se conserva la convención de `FRAME_SAMPLES = 1152` muestras/frame a la frecuencia base del track (44,1 kHz / 48 kHz), de modo que `totalFrameCount`, el progreso `0.0..1.0` de la cinta, el contador mecánico de 3 dígitos (`RESET` / `MEM`) y el bobinado rápido (`RWND` / `FFWD`) se comporten exactamente igual que en Java.
2. **Decodificación unificada sin `ffmpeg`:** `Symphonia` decodifica en streaming MP3, FLAC, Ogg Vorbis, AAC/M4A, ALAC y WAV directamente desde disco. El *seek* al iniciar a mitad de una pista es instantáneo (no carga el archivo completo en RAM). Las pistas inexistentes (`MissingTrack`) conservan su duración lógica en la cinta y se saltan limpiamente.
3. **Mezclador interno de baja latencia:** un único stream `cpal` permanece abierto en modo estéreo `f32` y mezcla en tiempo real:
   - Canal de música (con factor de ganancia `master_gain * loudness_gain` suavizado en rampa para evitar *clicks*).
   - Ruido de cinta en blanco (cinta sin pista).
   - Banco de `MechanicSounds` pre-sintetizados al arranque (`INSERT`, `EJECT`, `AUTO_STOP`, `REVERSE`, `WIND` en bucle y `KEY_CLICK`) con las mismas fórmulas DSP de [MechanicSounds.java](file:///c:/dev/java21/CassetteRetroPlayer/src/main/java/iamd/cassetteplayer/audio/MechanicSounds.java).
4. **Normalización EBU R 128 (`ebur128`):** pool de workers de baja prioridad que analiza pistas en segundo plano y cachea la ganancia en `~/.cache/cassette-retro-player/loudness.json` (por ruta + `mtime` + tamaño), evitando volver a medir canciones en arranques sucesivos.
5. **Grabación (`REC`):** captura de micrófono o *loopback* del sistema vía `cpal` (WASAPI loopback nativo en Windows; PipeWire/PulseAudio en Linux) codificando a FLAC con `flacenc`, con opción de fallback a `ffmpeg` si el usuario configura argumentos personalizados.

### 6.4 Motor 3D GPU (`crp-render3d`)

El corazón del salto de rendimiento está en mover la geometría de `CassetteMesh3D` a `wgpu`:

- **Sistema de coordenadas:** se mantienen exactamente las dimensiones físicas del cassette actual (`SHELL_HALF_W = 385.0`, `SHELL_HALF_H = 241.5`, `Z_SHELL = 34.0`, `SPOOL_X = 158.5`, `SPOOL_Y = +20.5`, `TAPE_MIN_R = 90.0`, `TAPE_MAX_R = 160.0`, `ROLLER_X = 316.0`, `ROLLER_Y = -192.5`, `EXPORT_SCALE_MM = 100.4 / 770.0`) para que la apariencia 3D y los `.obj/.mtl` exportados sean geométricamente equivalentes.
- **Separación de geometría estática vs dinámica:**
  - *Malla base compartida por `(ShellStyle, LabelShape)`* en VRAM: carcasa biselada, empuñaduras laterales, trapecio inferior, cavidad interna, 5 tornillos, puentes de ventana, plano de etiquetas A/B y cristal acrílico. Los colores y materiales pasan por *uniform buffer* (no hace falta duplicar vértices entre cassettes del mismo estilo).
  - *Partes con transformación por uniforme:* bobinas dentadas izquierda/derecha y rodelas guía inferiores (solo cambia su matriz de rotación en cada frame).
  - *Partes dinámicas regeneradas solo al cambiar el radio > 0,35 u:* cilindros de cinta enrollada izquierda/derecha y cinta tangente inferior (`partTapeLeft`, `partTapeRight`, `partTapeRibbon`).
- **Pipeline de 3 pasadas para translucidez física (`cassette.wgsl`):**
  - **Pass 0 (Back-face translucent):** caras traseras de carcasas `CRYSTAL_CLEAR` / `SMOKED_CLEAR`, alpha blending sin escritura en Z-buffer.
  - **Pass 1 (Opaque):** mecanismo interior, bobinas, rodelas, cinta, etiquetas A/B, tornillos y carcasas opacas con depth test + depth write y MSAA 4×.
  - **Pass 2 (Front-face translucent):** caras frontales translúcidas y cristal de ventana con iluminación 3 puntos, Fresnel y specular, usando *depth-peeling ligero* o *front-face cull* ordenado de atrás hacia delante para evitar auto-solapamiento.
- **Etiquetas 2D horneadas a textura:** los 12 diseños de `CassetteDesign` (`BASIC`, `RAINBOW`, `PLAIN`, `CHROME_90`, `GOLD_STUDIO`, `DIAGONAL_90`, `TECH_GRID`, `NEON_90`, `METAL_PRO`, `SUNBURST_90`, `CRYSTAL_CLEAR`, `PANORAMA_80`) se renderizan a una textura RGBA (ej. 1024×512) mediante `tiny-skia` + `cosmic-text` únicamente al cargar o editar el cassette, y se suben a VRAM.
- **Estantería eficiente (`LibraryView`):** los cassettes visibles se renderizan en GPU a miniaturas cacheadas (con política LRU ligada al viewport + margen de 1–2 filas), eliminando por completo la reserva de decenas de megabytes por cassette fuera de pantalla.

### 6.5 Interfaz de usuario y `DeckPanel` (`crp-app::ui`)

- **Navegación por vistas (equivalente a `CardLayout`):** `Library`, `Player` (con `CaseOverlay` desplegable encima), `DesignEditor` (con vista 3D orbital arrastrable con ratón) y `ContentEditor`, más `SearchModal` (`Ctrl+F`).
- **`DeckPanel` escalable (`REF_WIDTH = 1034`, `REF_HEIGHT = 196`):**
  - Capa estática (chasis metálico cepillado, biseles, serigrafía, escalas dB de los vúmetros) horneada a textura al cambiar el tamaño de la ventana.
  - Capa dinámica dibujada en GPU a 60 FPS: agujas de los 2 VU meters con sombra y LED de pico, tambores del contador mecánico de 3 dígitos, texto del track actual con desplazamiento si excede el ancho, LEDs de estado (`AUTO REV`, `MEM`, `DOLBY`, `SND`, `REC`), fader vertical de volumen y botones mecánicos de transporte con estado enclavado/hover.
- **Atajos de teclado preservados:** `Space` (Play/Stop), `←`/`→` (Rewind/FFWD), `PageUp`/`PageDown` (Track Search), `Ctrl+F` (Buscar), `I`/`Insert` (Carátula), `R` (Grabar), `0` (Reset contador), `Esc`/`Backspace` (Stop / volver a estantería), `Ctrl + Rueda` (columnas de estantería), `Rueda` sobre el deck (volumen).

---

## 7. Estrategia de verificación y pruebas

1. **Tests de regresión de biblioteca (`crp-core`):** fixture con archivos `~/.cassettelibrary.json` reales (formato v0.1.2 y formato caché extendido), verificando *round-trip* sin pérdida de campos ni corrupción, guardado atómico y manejo de conflictos externos.
2. **Tests de DSP y cinta (`crp-audio`):** verificación determinista de los 5 sonidos de `MechanicSounds`, cálculo de `LevelMeter` en dBFS, mapeo frame↔tiempo↔progreso y salto de pistas faltantes.
3. **Tests de geometría 3D (`crp-render3d`):** generación de las 5 carcasas sin vértices NaN ni triángulos degenerados, actualización de radios de cinta en `[0.0, 1.0]` y exportación `.obj/.mtl` verificable en Blender/visores externos.
4. **Benchmarks de recursos (release build):** validar en Windows el cumplimiento de metas (tiempo de arranque, RSS en Task Manager con 20+ cassettes, % CPU durante reproducción y flip 3D).

---

## 8. Hoja de ruta por fases

### Fase 0 — Scaffolding del workspace
- Crear `Cargo.toml` de workspace y los 4 crates (`crp-core`, `crp-audio`, `crp-render3d`, `crp-app`).
- Copiar/integrar los recursos mínimos (`cassette.ico`, `button14.wav`, `brownnoise.mp3`).
- Configurar perfil `release` (`lto = "thin"`, `codegen-units = 1`, `strip = true`, `opt-level = 3`) y compilación limpia en Windows.

### Fase 1 — Núcleo y motor de audio (MVP headless verificable)
- Implementar modelos y `json_library.rs` en `crp-core` con tests de compatibilidad sobre `~/.cassettelibrary.json`.
- Implementar `crp-audio` completo: `symphonia` + `cpal` + `ringbuf` + `lofty` + `MechanicSounds` + `LevelMeter` + `ebur128`.
- Validar reproducción real de MP3, FLAC, Ogg, Opus y M4A con *seek* instantáneo y ruidos mecánicos.

### Fase 2 — Motor 3D en GPU y etiquetas
- Portar `CassetteMesh3D` (las 5 carcasas y mecánica interna) + `ObjExporter3D` a `crp-render3d`.
- Implementar `cassette.wgsl` y las 3 pasadas en `wgpu` con MSAA 4×.
- Implementar el horneado de los 12 diseños de etiqueta (`tiny-skia` + `cosmic-text` + `fontdb`).

### Fase 3 — Aplicación de escritorio y Deck
- Integrar `eframe` + `wgpu` en `crp-app`.
- Construir `LibraryView` (estantería scrollable, columnas configurables, drag & drop de canciones y playlists `.m3u/.m3u8`).
- Construir `PlayerView` (cassette 3D girando + animación flip 180° + `CaseOverlay`) y `DeckPanel` completo (VU meters, contador, transporte, volumen).

### Fase 4 — Editores, integraciones de SO y pulido
- Implementar `DesignEditorView` (con órbita 3D), `ContentEditorView`, `SearchModal` y `Relocator`.
- Integrar `souvlaki` (teclas multimedia nativas), `Recorder` (`REC`) y `TapeMachine`.
- Auditoría de memoria/CPU, pruebas de larga duración y empaquetado final del binario `.exe`.
