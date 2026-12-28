use crate::model::{
    Cassette, CassetteDesign, CassetteDesignModel, CassetteLibrary, RgbColor, ShelfFolder, Side,
    Track, TrackMetadata,
};
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use tempfile::NamedTempFile;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum LibraryStorageError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone)]
pub struct LibraryLoadReport {
    pub library: CassetteLibrary,
    pub warnings: Vec<String>,
    pub incomplete: bool,
}

#[derive(Debug, Clone)]
pub enum LibrarySaveOutcome {
    Unchanged,
    Saved(PathBuf),
    SavedConflictCopy(PathBuf),
}

/// Manages reading and atomic saving of `~/.cassettelibrary.json` with 100% Java compatibility.
#[derive(Debug, Clone)]
pub struct LibraryStorage {
    path: PathBuf,
    loaded_content: Option<String>,
    loaded_modified: Option<SystemTime>,
    loaded_length: Option<u64>,
    incomplete: bool,
}

impl LibraryStorage {
    pub fn default_path() -> PathBuf {
        directories::UserDirs::new()
            .map(|u| u.home_dir().join(".cassettelibrary.json"))
            .unwrap_or_else(|| PathBuf::from(".cassettelibrary.json"))
    }

    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            loaded_content: None,
            loaded_modified: None,
            loaded_length: None,
            incomplete: false,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn read_file_state(path: &Path) -> (Option<SystemTime>, Option<u64>) {
        match fs::metadata(path) {
            Ok(meta) => (meta.modified().ok(), Some(meta.len())),
            Err(_) => (None, None),
        }
    }

    fn file_changed_by_others(&self) -> bool {
        let (modified, length) = Self::read_file_state(&self.path);
        modified != self.loaded_modified || length != self.loaded_length
    }

    /// Loads the library from disk. `probe_legacy_track` is called only for v0.1.2 plain-string track paths.
    pub fn load<F>(&mut self, mut probe_legacy_track: F) -> LibraryLoadReport
    where
        F: FnMut(&Path) -> Option<TrackMetadata>,
    {
        self.incomplete = false;
        let (m, l) = Self::read_file_state(&self.path);
        self.loaded_modified = m;
        self.loaded_length = l;

        let mut report = LibraryLoadReport {
            library: CassetteLibrary::default(),
            warnings: Vec::new(),
            incomplete: false,
        };

        let raw = match fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                self.loaded_content = Some(Self::serialize_library(&report.library));
                return report;
            }
            Err(e) => {
                self.incomplete = true;
                report.incomplete = true;
                report
                    .warnings
                    .push(format!("Could not read library {}: {e}", self.path.display()));
                return report;
            }
        };

        let parsed: Vec<JsonDirectory> = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(e) => {
                self.incomplete = true;
                report.incomplete = true;
                report.warnings.push(format!(
                    "The cassette library could not be parsed ({}): {e}",
                    self.path.display()
                ));
                return report;
            }
        };

        if let Some(dir) = parsed.into_iter().next() {
            let mut valid_folder_ids = std::collections::HashSet::new();
            for jf in dir.folders {
                if !jf.id.trim().is_empty() && valid_folder_ids.insert(jf.id.clone()) {
                    let shelf_pos = match (jf.shelf_row, jf.shelf_col) {
                        (Some(r), Some(c)) => Some((r, c)),
                        _ => None,
                    };
                    report.library.folders.push(ShelfFolder {
                        id: jf.id,
                        name: if jf.name.trim().is_empty() {
                            "Folder".to_string()
                        } else {
                            jf.name
                        },
                        shelf_pos,
                    });
                }
            }
            for (idx, jc) in dir.cassettes.into_iter().enumerate() {
                match Self::from_json_cassette(jc, &mut probe_legacy_track) {
                    Ok(mut cassette) => {
                        if let Some(ref fid) = cassette.folder_id {
                            if !valid_folder_ids.contains(fid) {
                                cassette.folder_id = None;
                            }
                        }
                        report.library.add(cassette);
                    }
                    Err(msg) => {
                        self.incomplete = true;
                        report.incomplete = true;
                        report
                            .warnings
                            .push(format!("Skipped cassette #{idx}: {msg}"));
                    }
                }
            }
            report.library.prune_empty_folders();
        }

        self.loaded_content = Some(raw);
        report
    }

    pub fn save(
        &mut self,
        library: &CassetteLibrary,
    ) -> Result<LibrarySaveOutcome, LibraryStorageError> {
        let content = Self::serialize_library(library);
        if self.loaded_content.as_deref() == Some(content.as_str()) {
            return Ok(LibrarySaveOutcome::Unchanged);
        }

        if self.file_changed_by_others() {
            let stamp = Local::now().format("%Y%m%d-%H%M%S");
            let copy_path = PathBuf::from(format!("{}.player-{stamp}", self.path.display()));
            fs::write(&copy_path, content.as_bytes())?;
            return Ok(LibrarySaveOutcome::SavedConflictCopy(copy_path));
        }

        if self.incomplete && self.path.is_file() {
            let stamp = Local::now().format("%Y%m%d-%H%M%S");
            let backup_path = PathBuf::from(format!("{}.unreadable-{stamp}", self.path.display()));
            let _ = fs::copy(&self.path, &backup_path);
            self.incomplete = false;
        }

        let parent = self
            .path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(parent)?;

        let mut tmp = NamedTempFile::new_in(parent)?;
        tmp.write_all(content.as_bytes())?;
        tmp.flush()?;
        tmp.persist(&self.path).map_err(|e| e.error)?;

        self.loaded_content = Some(content);
        let (m, l) = Self::read_file_state(&self.path);
        self.loaded_modified = m;
        self.loaded_length = l;

        Ok(LibrarySaveOutcome::Saved(self.path.clone()))
    }

    pub fn serialize_library(library: &CassetteLibrary) -> String {
        let dir = JsonDirectory {
            name: "default".to_string(),
            folders: library
                .folders
                .iter()
                .map(|f| JsonFolder {
                    id: f.id.clone(),
                    name: f.name.clone(),
                    shelf_row: f.shelf_pos.map(|(r, _)| r),
                    shelf_col: f.shelf_pos.map(|(_, c)| c),
                })
                .collect(),
            cassettes: library.cassettes.iter().map(Self::to_json_cassette).collect(),
        };
        let payload = vec![dir];
        let mut buf = Vec::new();
        let formatter = serde_json::ser::PrettyFormatter::with_indent(b"    ");
        let mut ser = serde_json::Serializer::with_formatter(&mut buf, formatter);
        payload.serialize(&mut ser).expect("in-memory JSON serialize");
        String::from_utf8(buf).expect("valid utf8 json")
    }

    fn to_json_cassette(c: &Cassette) -> JsonCassette {
        let label_colors: Vec<String> = c
            .design
            .label_colors
            .iter()
            .map(|col| col.to_hex_string())
            .collect();
        let serialize_side_tracks = |tracks: &[Track]| -> Vec<JsonTrackEntry> {
            // Trim trailing blank filler (recomputed automatically by `balance_blank_tape`),
            // while preserving any interior/leading blank gaps from mid-tape recordings.
            let mut end = tracks.len();
            while end > 0 && tracks[end - 1].is_blank() {
                end -= 1;
            }
            tracks[..end]
                .iter()
                .map(|t| match t {
                    Track::Audio(m) => JsonTrackEntry::Cached(m.clone()),
                    Track::Blank { total_frame_count } => JsonTrackEntry::Blank {
                        blank_frames: *total_frame_count,
                    },
                })
                .collect()
        };
        JsonCassette {
            design: JsonDesign {
                design_type: c.design.design.java_name().to_string(),
                header_font_family: c.design.header_font_family.clone(),
                body_text_font_family: c.design.body_text_font_family.clone(),
                case_color: c.design.case_color.to_hex_string(),
                case_translucency: c.design.case_translucency,
                label_color: label_colors,
                spool_color: c.design.spool_color.to_hex_string(),
                text_color: c.design.text_color.to_hex_string(),
            },
            status: JsonStatus {
                side: c.current_side.as_str().to_string(),
                progress: c.progress(),
            },
            tape_minutes: if c.tape_minutes > 0 { Some(c.tape_minutes) } else { None },
            write_protected: Some(c.write_protected),
            shelf_row: c.shelf_pos.map(|(r, _)| r),
            shelf_col: c.shelf_pos.map(|(_, col)| col),
            folder_id: c.folder_id.clone(),
            side_a: JsonSide {
                header_line: c.side_a.header_line.clone(),
                body_text: c.side_a.body_text.clone(),
                tracks: serialize_side_tracks(&c.side_a.tracks),
            },
            side_b: JsonSide {
                header_line: c.side_b.header_line.clone(),
                body_text: c.side_b.body_text.clone(),
                tracks: serialize_side_tracks(&c.side_b.tracks),
            },
        }
    }

    fn from_json_cassette<F>(
        jc: JsonCassette,
        probe_legacy_track: &mut F,
    ) -> Result<Cassette, String>
    where
        F: FnMut(&Path) -> Option<TrackMetadata>,
    {
        let convert_tracks = |entries: Vec<JsonTrackEntry>, probe: &mut F| -> Vec<Track> {
            entries
                .into_iter()
                .map(|entry| match entry {
                    JsonTrackEntry::Cached(meta) => Track::Audio(meta),
                    JsonTrackEntry::Blank { blank_frames } => Track::Blank {
                        total_frame_count: blank_frames,
                    },
                    JsonTrackEntry::LegacyPath(p) => {
                        let path = PathBuf::from(p);
                        Track::Audio(
                            probe(&path).unwrap_or_else(|| TrackMetadata::fallback_from_path(path)),
                        )
                    }
                })
                .collect()
        };

        let tracks_a = convert_tracks(jc.side_a.tracks, probe_legacy_track);
        let tracks_b = convert_tracks(jc.side_b.tracks, probe_legacy_track);

        let design_enum = CassetteDesign::from_java_name(&jc.design.design_type);
        let mut label_colors: Vec<RgbColor> = jc
            .design
            .label_color
            .iter()
            .filter_map(|s| RgbColor::parse_hex(s))
            .collect();
        if label_colors.is_empty() {
            label_colors.push(RgbColor::WHITE);
        }
        let design = CassetteDesignModel {
            design: design_enum,
            case_color: RgbColor::parse_hex(&jc.design.case_color)
                .unwrap_or(RgbColor::from_hex(0x22252A)),
            case_translucency: jc.design.case_translucency.map(|t| t.clamp(0.0, 1.0)),
            label_colors,
            spool_color: RgbColor::parse_hex(&jc.design.spool_color).unwrap_or(RgbColor::WHITE),
            text_color: RgbColor::parse_hex(&jc.design.text_color).unwrap_or(RgbColor::BLACK),
            header_font_family: jc.design.header_font_family,
            body_text_font_family: jc.design.body_text_font_family,
        };

        let mut cassette = Cassette::from_sides(Vec::new(), Vec::new(), design);
        cassette.side_a.tracks = tracks_a;
        cassette.side_b.tracks = tracks_b;
        if let Some(mins) = jc.tape_minutes.filter(|&m| m > 0) {
            cassette.tape_minutes = mins;
        }
        cassette.write_protected = jc
            .write_protected
            .unwrap_or(cassette.tape_minutes == 0);
        cassette.shelf_pos = match (jc.shelf_row, jc.shelf_col) {
            (Some(r), Some(c)) => Some((r, c)),
            _ => None,
        };
        cassette.folder_id = jc.folder_id.filter(|id| !id.trim().is_empty());
        cassette.balance_blank_tape();
        cassette.side_a.header_line = jc.side_a.header_line;
        cassette.side_a.body_text = jc.side_a.body_text;
        cassette.side_b.header_line = jc.side_b.header_line;
        cassette.side_b.body_text = jc.side_b.body_text;

        let side = match jc.status.side.as_str() {
            "B" => Side::B,
            _ => Side::A,
        };
        cassette.current_side = side;
        cassette.set_progress(jc.status.progress);

        Ok(cassette)
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct JsonDirectory {
    name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    folders: Vec<JsonFolder>,
    cassettes: Vec<JsonCassette>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct JsonFolder {
    id: String,
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    shelf_row: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    shelf_col: Option<usize>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct JsonCassette {
    design: JsonDesign,
    status: JsonStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tape_minutes: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    write_protected: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    shelf_row: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    shelf_col: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    folder_id: Option<String>,
    side_a: JsonSide,
    side_b: JsonSide,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct JsonDesign {
    #[serde(rename = "type")]
    design_type: String,
    #[serde(default = "default_font")]
    header_font_family: String,
    #[serde(default = "default_font")]
    body_text_font_family: String,
    case_color: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    case_translucency: Option<f32>,
    label_color: Vec<String>,
    spool_color: String,
    text_color: String,
}

fn default_font() -> String {
    "Arial".to_string()
}

#[derive(Debug, Serialize, Deserialize)]
struct JsonStatus {
    side: String,
    progress: f64,
}

fn deserialize_null_string<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(Option::<String>::deserialize(deserializer)?.unwrap_or_default())
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct JsonSide {
    #[serde(default, deserialize_with = "deserialize_null_string")]
    header_line: String,
    #[serde(default, deserialize_with = "deserialize_null_string")]
    body_text: String,
    #[serde(default)]
    tracks: Vec<JsonTrackEntry>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged)]
enum JsonTrackEntry {
    Cached(TrackMetadata),
    Blank {
        #[serde(rename = "blankFrames")]
        blank_frames: u32,
    },
    LegacyPath(String),
}
