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
        "Remove" => "Entfernen",
        "Open file location..." => "Ordner der Datei öffnen...",
        "Edit case design..." => "Aussehen bearbeiten...",
        "Edit content..." => "Inhalt bearbeiten...",
        "Delete" => "Löschen",
        "Recording" => "Aufnahme",
        "Blank tape" => "Leerband",
        "Find missing files..." => "Fehlende Dateien suchen...",
        "Export 3D OBJ..." => "Als 3D-OBJ exportieren...",
        "Reset 3D view" => "3D-Ansicht zurücksetzen",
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
        "Remove" => "Eliminar",
        "Open file location..." => "Abrir ubicación...",
        "Edit case design..." => "Editar diseño...",
        "Edit content..." => "Editar contenido...",
        "Delete" => "Borrar",
        "Recording" => "Grabación",
        "Blank tape" => "Cinta en blanco",
        "Find missing files..." => "Buscar archivos faltantes...",
        "Export 3D OBJ..." => "Exportar OBJ 3D...",
        "Reset 3D view" => "Restablecer vista 3D",
        _ => return None,
    })
}
