#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    En,
    De,
    Es,
}

impl Language {
    pub fn from_code(code: &str) -> Self {
        let c = code.trim().to_ascii_lowercase();
        if c.starts_with("de") {
            Self::De
        } else if c.starts_with("es") {
            Self::Es
        } else {
            Self::En
        }
    }
}

pub fn tr(lang: Language, english: &'static str) -> &'static str {
    match lang {
        Language::En => english,
        Language::De => translate_de(english).unwrap_or(english),
        Language::Es => translate_es(english).unwrap_or(english),
    }
}

fn translate_de(en: &str) -> Option<&'static str> {
    Some(match en {
        "Find a track" => "Titel suchen",
        "Drag music files" => "Musikdateien hierher ziehen,",
        "to create a new cassette." => "um eine neue Kassette anzulegen.",
        "Design:" => "Bauart:",
        "Case color:" => "Gehäusefarbe:",
        "Label color:" => "Etikettfarbe:",
        "Text color:" => "Schriftfarbe:",
        "Spool color:" => "Spulenfarbe:",
        "Header font:" => "Schrift der Kopfzeile:",
        "Text font:" => "Schrift des Textes:",
        "Side A" => "Seite A",
        "Side B" => "Seite B",
        "Return" => "Zurück",
        "Header line:" => "Kopfzeile:",
        "Body text:" => "Text:",
        "Move up" => "Nach oben",
        "Move down" => "Nach unten",
        "Move to Side A" => "Auf Seite A verschieben",
        "Move to Side B" => "Auf Seite B verschieben",
        "Remove" => "Entfernen",
        "Add tracks..." => "Titel hinzufügen...",
        "Open file location..." => "Ordner der Datei öffnen...",
        "Edit case design..." => "Aussehen bearbeiten...",
        "Edit content..." => "Inhalt bearbeiten...",
        "Show track list (I)" => "Titelliste anzeigen (I)",
        "Delete" => "Löschen",
        "Recording" => "Aufnahme",
        "Blank tape" => "Leerband",
        "Find missing files..." => "Fehlende Dateien suchen...",
        "Export 3D OBJ..." => "Als 3D-OBJ exportieren...",
        "Reset 3D view" => "3D-Ansicht zurücksetzen",
        "Open file" => "Datei öffnen",
        "Open folder" => "Ordner öffnen",
        "Close" => "Schließen",
        "Title" => "Titel",
        "Artist" => "Künstler",
        "Duration" => "Dauer",
        "Reset tape counter to 000 (Key 0)" => "Nulltaste: stellt das Zählwerk an dieser Bandstelle auf 000 (Taste 0)",
        "Memory stop: rewind stops at 000" => "Memory-Stopp: der Rücklauf hält, wo das Zählwerk 000 zeigt",
        "Auto Reverse mode: OFF / ONCE / LOOP" => "Auto-Reverse: AUS / EINMAL / SCHLEIFE",
        "Track Search Back (Page Up)" => "Titelsuche zurück (Bild auf)",
        "Track Search Forward (Page Down)" => "Titelsuche vor (Bild ab)",
        "Open/close cassette case inlay tracklist (Key I)" => "Hülle der Kassette mit Titelliste öffnen/schließen (Taste I)",
        "Search tracks across all cassettes (Ctrl+F)" => "Titel in allen Kassetten suchen (Strg+F)",
        "Start / stop audio recording onto this side (Key R)" => "Aufnahme auf diese Seite starten / beenden (Taste R)",
        "Toggle synthesized mechanism & button noises" => "Geräusche der Mechanik und Tasten umschalten",
        "EBU R 128 loudness levelling: keeps all tracks at balanced loudness" => "Pegelausgleich (EBU R 128): jeder Titel spielt gleich laut",
        "Toggle recording input source (System audio loopback / Microphone)" => "Aufnahmequelle wechseln (Systemton / Mikrofon)",
        "Volume: drag fader or scroll mouse wheel" => "Lautstärke: Regler ziehen oder am Mausrad drehen",
        "Eject cassette and return to shelf (Esc)" => "Kassette auswerfen und zurück ins Regal (Esc)",
        "Stop tape" => "Band anhalten",
        "Rewind tape (Left Arrow)" => "Zurückspulen (Pfeil links)",
        "Play cassette (Space)" => "Abspielen (Leertaste)",
        "Fast forward tape (Right Arrow)" => "Vorspulen (Pfeil rechts)",
        "Pause / resume playback" => "Pause / Fortsetzen",
        "Flip cassette to the other side (3D)" => "Kassette auf die andere Seite wenden (3D)",
        "Artist, title, album, or cassette name..." => "Künstler, Titel, Album oder Kassettenname...",
        "Type keywords to search across all cassettes (accents ignored)." => "Suchbegriffe eingeben (Groß-/Kleinschreibung und Akzente egal).",
        "No matching tracks found." => "Keine passenden Titel gefunden.",
        "Drop audio files onto Side A or Side B to add tracks." => "Musikdateien auf Seite A oder B ziehen, um Titel hinzuzufügen.",
        _ => return None,
    })
}

fn translate_es(en: &str) -> Option<&'static str> {
    Some(match en {
        "Find a track" => "Buscar pista",
        "Drag music files" => "Arrastra archivos de música",
        "to create a new cassette." => "para crear un nuevo cassette.",
        "Design:" => "Diseño:",
        "Case color:" => "Color carcasa:",
        "Label color:" => "Color etiqueta:",
        "Text color:" => "Color texto:",
        "Spool color:" => "Color bobinas:",
        "Header font:" => "Fuente cabecera:",
        "Text font:" => "Fuente texto:",
        "Side A" => "Cara A",
        "Side B" => "Cara B",
        "Return" => "Volver",
        "Header line:" => "Cabecera:",
        "Body text:" => "Texto:",
        "Move up" => "Subir",
        "Move down" => "Bajar",
        "Move to Side A" => "Mover a Cara A",
        "Move to Side B" => "Mover a Cara B",
        "Remove" => "Eliminar",
        "Add tracks..." => "Añadir pistas...",
        "Open file location..." => "Abrir ubicación...",
        "Edit case design..." => "Editar diseño...",
        "Edit content..." => "Editar contenido...",
        "Show track list (I)" => "Ver lista de pistas (I)",
        "Delete" => "Borrar",
        "Recording" => "Grabación",
        "Blank tape" => "Cinta en blanco",
        "Find missing files..." => "Buscar archivos faltantes...",
        "Export 3D OBJ..." => "Exportar OBJ 3D...",
        "Reset 3D view" => "Restablecer vista 3D",
        "Open file" => "Abrir archivo",
        "Open folder" => "Abrir carpeta",
        "Close" => "Cerrar",
        "Title" => "Título",
        "Artist" => "Artista",
        "Duration" => "Duración",
        "Reset tape counter to 000 (Key 0)" => "Poner contador a 000 (Tecla 0)",
        "Memory stop: rewind stops at 000" => "Parada en memoria: rebobinar se detiene en 000",
        "Auto Reverse mode: OFF / ONCE / LOOP" => "Auto Reverse: OFF / ONCE / LOOP",
        "Track Search Back (Page Up)" => "Buscar pista anterior (Re Pág)",
        "Track Search Forward (Page Down)" => "Buscar pista siguiente (Av Pág)",
        "Open/close cassette case inlay tracklist (Key I)" => "Abrir/cerrar carátula con lista de pistas (Tecla I)",
        "Search tracks across all cassettes (Ctrl+F)" => "Buscar pistas en todos los cassettes (Ctrl+F)",
        "Start / stop audio recording onto this side (Key R)" => "Iniciar / detener grabación en esta cara (Tecla R)",
        "Toggle synthesized mechanism & button noises" => "Activar/desactivar ruidos mecánicos y de botones",
        "EBU R 128 loudness levelling: keeps all tracks at balanced loudness" => "Nivelación EBU R 128: mantiene todas las pistas al mismo volumen",
        "Toggle recording input source (System audio loopback / Microphone)" => "Cambiar fuente de grabación (Audio del sistema / Micrófono)",
        "Volume: drag fader or scroll mouse wheel" => "Volumen: arrastra el fader o usa la rueda del ratón",
        "Eject cassette and return to shelf (Esc)" => "Expulsar cinta y volver a la estantería (Esc)",
        "Stop tape" => "Detener cinta",
        "Rewind tape (Left Arrow)" => "Rebobinar (Flecha izquierda)",
        "Play cassette (Space)" => "Reproducir (Espacio)",
        "Fast forward tape (Right Arrow)" => "Avanzar rápido (Flecha derecha)",
        "Pause / resume playback" => "Pausar / reanudar",
        "Flip cassette to the other side (3D)" => "Girar cassette a la otra cara (3D)",
        "Artist, title, album, or cassette name..." => "Artista, título, álbum o nombre del cassette...",
        "Type keywords to search across all cassettes (accents ignored)." => "Escribe palabras para buscar en todos los cassettes (sin acentos).",
        "No matching tracks found." => "No se encontraron pistas.",
        "Drop audio files onto Side A or Side B to add tracks." => "Arrastra archivos de audio sobre Cara A o Cara B para añadir pistas.",
        _ => return None,
    })
}
