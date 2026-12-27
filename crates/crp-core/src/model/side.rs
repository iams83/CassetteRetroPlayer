use super::track::{Track, TrackMetadata};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Side {
    A,
    B,
}

impl Side {
    pub const BOTH: [Self; 2] = [Self::A, Self::B];

    pub fn reverse(self) -> Self {
        match self {
            Self::A => Self::B,
            Self::B => Self::A,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::B => "B",
        }
    }
}

/// One side (A or B) of a cassette, holding tracks + trailing blank tape filler and printed label text.
#[derive(Debug, Clone, PartialEq)]
pub struct CassetteSide {
    pub side: Side,
    pub tracks: Vec<Track>,
    pub header_line: String,
    pub body_text: String,
    pub quality_bitrate: String,
    pub quality_channels: String,
    /// Current playback/tape position in frames on this side (`0..=total_frame_count()`).
    pub current_frame: u32,
}

impl CassetteSide {
    pub fn new(side: Side) -> Self {
        Self {
            side,
            tracks: Vec::new(),
            header_line: String::new(),
            body_text: String::new(),
            quality_bitrate: String::new(),
            quality_channels: String::new(),
            current_frame: 0,
        }
    }

    pub fn audio_tracks(&self) -> impl Iterator<Item = &TrackMetadata> {
        self.tracks.iter().filter_map(Track::metadata)
    }

    pub fn audio_track_count(&self) -> usize {
        self.tracks.iter().filter(|t| !t.is_blank()).count()
    }

    pub fn total_frame_count(&self) -> u32 {
        self.tracks.iter().map(Track::total_frame_count).sum()
    }

    pub fn duration_seconds(&self) -> f64 {
        self.tracks.iter().map(Track::duration_seconds).sum()
    }

    pub fn audio_duration_seconds(&self) -> f64 {
        self.tracks
            .iter()
            .filter(|t| !t.is_blank())
            .map(Track::duration_seconds)
            .sum()
    }

    pub fn progress(&self) -> f64 {
        let total = self.total_frame_count();
        if total == 0 {
            0.0
        } else {
            (self.current_frame as f64 / total as f64).clamp(0.0, 1.0)
        }
    }

    pub fn set_current_frame(&mut self, frame: u32) {
        self.current_frame = frame.min(self.total_frame_count());
    }

    /// Returns `(track_index, frame_within_track)` for a given side-wide frame.
    pub fn locate_frame(&self, frame: u32) -> Option<(usize, u32)> {
        if self.tracks.is_empty() {
            return None;
        }
        let mut acc = 0u32;
        for (idx, track) in self.tracks.iter().enumerate() {
            let len = track.total_frame_count();
            if frame < acc.saturating_add(len) || idx == self.tracks.len() - 1 {
                return Some((idx, frame.saturating_sub(acc).min(len)));
            }
            acc = acc.saturating_add(len);
        }
        None
    }

    /// Start frame of track `index` on this side.
    pub fn track_start_frame(&self, index: usize) -> u32 {
        self.tracks
            .iter()
            .take(index)
            .map(Track::total_frame_count)
            .sum()
    }

    /// Start time in seconds of track `index` on this side.
    pub fn track_start_seconds(&self, index: usize) -> f64 {
        self.tracks
            .iter()
            .take(index)
            .map(Track::duration_seconds)
            .sum()
    }

    /// Current playback position in seconds.
    pub fn position_seconds(&self) -> f64 {
        self.seconds_at_frame(self.current_frame)
    }

    pub fn seconds_at_frame(&self, frame: u32) -> f64 {
        let mut acc_frames = 0u32;
        let mut acc_secs = 0.0;
        for track in &self.tracks {
            let len = track.total_frame_count();
            if frame <= acc_frames.saturating_add(len) {
                let within = frame.saturating_sub(acc_frames);
                return acc_secs + within as f64 * track.frame_seconds();
            }
            acc_frames = acc_frames.saturating_add(len);
            acc_secs += track.duration_seconds();
        }
        acc_secs
    }

    /// Converts a time in seconds on this side into the closest frame index.
    pub fn frame_at_seconds(&self, seconds: f64) -> u32 {
        if seconds <= 0.0 {
            return 0;
        }
        let mut acc_frames = 0u32;
        let mut acc_secs = 0.0;
        for track in &self.tracks {
            let dur = track.duration_seconds();
            if seconds <= acc_secs + dur {
                let local_secs = (seconds - acc_secs).max(0.0);
                let local_frame = (local_secs / track.frame_seconds()).round() as u32;
                return acc_frames
                    .saturating_add(local_frame.min(track.total_frame_count()));
            }
            acc_frames = acc_frames.saturating_add(track.total_frame_count());
            acc_secs += dur;
        }
        acc_frames
    }

    /// Current track under the playback head.
    pub fn current_track(&self) -> Option<(usize, &Track, u32)> {
        let (idx, local) = self.locate_frame(self.current_frame)?;
        Some((idx, &self.tracks[idx], local))
    }

    /// Automatically synthesizes header & body text from track metadata (matches Java's `autoWritePrintedText`).
    pub fn auto_write_printed_text(&mut self) {
        let audio: Vec<&TrackMetadata> = self.audio_tracks().collect();
        if audio.is_empty() {
            self.header_line.clear();
            self.body_text.clear();
            self.quality_bitrate.clear();
            self.quality_channels.clear();
            return;
        }

        let mut common_artist: Option<&str> = Some(audio[0].artist.as_str()).filter(|s| !s.is_empty());
        let mut common_album: Option<&str> = Some(audio[0].album.as_str()).filter(|s| !s.is_empty());
        let mut common_year: Option<&str> = Some(audio[0].year.as_str()).filter(|s| s.len() > 1);
        let mut titles = Vec::new();

        for m in &audio {
            if let Some(a) = common_artist {
                if !m.artist.is_empty() && m.artist != a {
                    common_artist = None;
                }
            }
            if let Some(al) = common_album {
                if !m.album.is_empty() && m.album != al {
                    common_album = None;
                }
            }
            if let Some(y) = common_year {
                if m.year.len() > 1 && m.year != y {
                    common_year = None;
                }
            }
            let title = m.display_title();
            if !title.is_empty() {
                titles.push(title);
            }
        }

        let mut header = match (common_artist, common_album) {
            (Some(a), Some(al)) => format!("{a} - {al}"),
            (Some(a), None) => a.to_string(),
            _ => "Various Artists".to_string(),
        };
        if let Some(y) = common_year {
            header.push_str(&format!(" ({y})"));
        }

        let quality_bitrate = audio[0].bitrate.clone();
        let quality_channels = audio[0].channels.clone();
        self.quality_bitrate = quality_bitrate;
        self.quality_channels = quality_channels;
        self.header_line = header;
        self.body_text = titles.join(" - ");
    }

    /// Updates quality bitrate/channel indicators from the first audio track without overwriting user-edited text.
    pub fn refresh_quality_from_tracks(&mut self) {
        let first = self
            .audio_tracks()
            .next()
            .map(|m| (m.bitrate.clone(), m.channels.clone()));
        if let Some((br, ch)) = first {
            self.quality_bitrate = br;
            self.quality_channels = ch;
        } else {
            self.quality_bitrate.clear();
            self.quality_channels.clear();
        }
    }
}
