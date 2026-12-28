use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Samples per logical tape frame (matching MP3 MPEG-1 Layer III and Java's `FfmpegFilePlayer.FRAME_SAMPLES`).
pub const FRAME_SAMPLES: u32 = 1152;

/// Duration of one frame of blank tape at 44.1 kHz (~26.122 ms).
pub const BLANK_FRAME_SECONDS: f64 = 1152.0 / 44_100.0;

/// Supported audio file extensions.
pub const AUDIO_EXTENSIONS: &[&str] = &[
    "mp3", "opus", "ogg", "oga", "flac", "m4a", "aac", "mp4", "wav", "aif", "aiff", "wma", "ape",
    "wv", "mka", "webm", "mpc",
];

pub const PLAYLIST_EXTENSIONS: &[&str] = &["m3u", "m3u8"];

pub fn file_extension_lower(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default()
}

pub fn is_audio_file(path: &Path) -> bool {
    let ext = file_extension_lower(path);
    AUDIO_EXTENSIONS.contains(&ext.as_str())
}

pub fn is_playlist_file(path: &Path) -> bool {
    let ext = file_extension_lower(path);
    PLAYLIST_EXTENSIONS.contains(&ext.as_str())
}

fn is_zero_f64(v: &f64) -> bool {
    v.abs() < 1e-6
}

/// Cached track metadata matching Java's `MP3FilePlayerWrapper.MP3CachedData` JSON schema,
/// with optional non-destructive `clipStartSeconds` for virtual tape overdubs/splices.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackMetadata {
    pub file: PathBuf,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub year: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub bitrate: String,
    #[serde(default)]
    pub channels: String,
    pub track_length: f64,
    pub total_frame_count: u32,
    /// Start offset inside `file` in seconds (`0.0` = from beginning; omitted in JSON when zero).
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub clip_start_seconds: f64,
}

impl TrackMetadata {
    pub fn frame_seconds(&self) -> f64 {
        if self.total_frame_count > 0 && self.track_length > 0.0 {
            self.track_length / self.total_frame_count as f64
        } else {
            BLANK_FRAME_SECONDS
        }
    }

    pub fn display_title(&self) -> String {
        let t = self.title.trim();
        if !t.is_empty() {
            return t.to_string();
        }
        self.file
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Unknown")
            .to_string()
    }

    pub fn is_missing(&self) -> bool {
        !self.file.is_file()
    }

    /// Returns a non-destructive sub-clip of this track starting `offset_seconds` into it
    /// with duration `duration_seconds` (never touches the underlying file on disk).
    pub fn slice(&self, offset_seconds: f64, duration_seconds: f64) -> Self {
        let dur = duration_seconds.max(BLANK_FRAME_SECONDS);
        let fsec = self.frame_seconds();
        let frames = (dur / fsec).round().max(1.0) as u32;
        let mut out = self.clone();
        out.clip_start_seconds = (self.clip_start_seconds + offset_seconds.max(0.0)).max(0.0);
        out.track_length = dur;
        out.total_frame_count = frames;
        out
    }

    /// Fallback metadata when only a path is known (e.g. legacy v0.1.2 JSON without file probing).
    pub fn fallback_from_path(path: PathBuf) -> Self {
        let title = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Track")
            .to_string();
        let default_length = 180.0;
        let frames = (default_length / BLANK_FRAME_SECONDS).round() as u32;
        Self {
            file: path,
            artist: String::new(),
            album: String::new(),
            year: String::new(),
            title,
            bitrate: String::new(),
            channels: "Stereo".to_string(),
            track_length: default_length,
            total_frame_count: frames,
            clip_start_seconds: 0.0,
        }
    }
}

/// A slot on a cassette side: either a real audio file track or blank magnetic tape filler.
#[derive(Debug, Clone, PartialEq)]
pub enum Track {
    Audio(TrackMetadata),
    Blank { total_frame_count: u32 },
}

impl Track {
    pub fn is_blank(&self) -> bool {
        matches!(self, Self::Blank { .. })
    }

    pub fn metadata(&self) -> Option<&TrackMetadata> {
        match self {
            Self::Audio(m) => Some(m),
            Self::Blank { .. } => None,
        }
    }

    pub fn metadata_mut(&mut self) -> Option<&mut TrackMetadata> {
        match self {
            Self::Audio(m) => Some(m),
            Self::Blank { .. } => None,
        }
    }

    pub fn total_frame_count(&self) -> u32 {
        match self {
            Self::Audio(m) => m.total_frame_count.max(1),
            Self::Blank { total_frame_count } => *total_frame_count,
        }
    }

    pub fn frame_seconds(&self) -> f64 {
        match self {
            Self::Audio(m) => m.frame_seconds(),
            Self::Blank { .. } => BLANK_FRAME_SECONDS,
        }
    }

    pub fn duration_seconds(&self) -> f64 {
        self.total_frame_count() as f64 * self.frame_seconds()
    }
}
