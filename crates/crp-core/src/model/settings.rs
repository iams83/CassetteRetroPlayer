use super::cassette::Cassette;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TransportStatus {
    #[default]
    Menu,
    Stop,
    Rwnd,
    Play,
    Ffwd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AutoReverse {
    #[default]
    Off,
    Once,
    Loop,
}

impl AutoReverse {
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::Once,
            Self::Once => Self::Loop,
            Self::Loop => Self::Off,
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Off => "OFF",
            Self::Once => "ONCE",
            Self::Loop => "LOOP",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TapeType {
    #[default]
    Conf,
    I,
    II,
    IV,
}

impl TapeType {
    pub fn next(self) -> Self {
        match self {
            Self::Conf => Self::I,
            Self::I => Self::II,
            Self::II => Self::IV,
            Self::IV => Self::Conf,
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Conf => "CONF",
            Self::I => "I",
            Self::II => "II",
            Self::IV => "IV",
        }
    }
}

/// Persisted user switches and preferences (replaces Java's `DeckSettings` + `Preferences`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeckSettings {
    pub auto_reverse: AutoReverse,
    pub tape_type: TapeType,
    pub mechanic_sounds: bool,
    pub dolby: bool,
    pub levelling: bool,
    pub memory_stop: bool,
    pub record_microphone: bool,
    pub library_columns: usize,
    pub master_volume: u8,
    pub mechanic_volume: u8,
    pub language: String,
}

impl Default for DeckSettings {
    fn default() -> Self {
        Self {
            auto_reverse: AutoReverse::Off,
            tape_type: TapeType::Conf,
            mechanic_sounds: true,
            dolby: true,
            levelling: true,
            memory_stop: false,
            record_microphone: false,
            library_columns: 4,
            master_volume: 75,
            mechanic_volume: 22,
            language: "auto".to_string(),
        }
    }
}

impl DeckSettings {
    pub const MIN_COLUMNS: usize = 2;
    pub const MAX_COLUMNS: usize = 10;

    pub fn set_columns(&mut self, cols: usize) {
        self.library_columns = cols.clamp(Self::MIN_COLUMNS, Self::MAX_COLUMNS);
    }

    pub fn set_master_volume(&mut self, vol: u8) {
        self.master_volume = vol.min(100);
    }
}

/// The full cassette library collection + currently loaded cassette index.
#[derive(Debug, Clone, Default)]
pub struct CassetteLibrary {
    pub cassettes: Vec<Cassette>,
    pub current_index: Option<usize>,
}

impl CassetteLibrary {
    pub fn current(&self) -> Option<&Cassette> {
        self.current_index.and_then(|i| self.cassettes.get(i))
    }

    pub fn current_mut(&mut self) -> Option<&mut Cassette> {
        self.current_index.and_then(|i| self.cassettes.get_mut(i))
    }

    pub fn add(&mut self, cassette: Cassette) -> usize {
        self.cassettes.push(cassette);
        self.cassettes.len() - 1
    }

    pub fn remove(&mut self, index: usize) -> Option<Cassette> {
        if index >= self.cassettes.len() {
            return None;
        }
        let removed = self.cassettes.remove(index);
        self.current_index = match self.current_index {
            Some(cur) if cur == index => None,
            Some(cur) if cur > index => Some(cur - 1),
            other => other,
        };
        Some(removed)
    }
}
