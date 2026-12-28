use super::design::CassetteDesignModel;
use super::side::{CassetteSide, Side};
use super::track::{BLANK_FRAME_SECONDS, Track, TrackMetadata};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;

/// A two-sided Compact Cassette with design metadata, tape position, and tracks.
#[derive(Debug, Clone, PartialEq)]
pub struct Cassette {
    pub design: CassetteDesignModel,
    pub side_a: CassetteSide,
    pub side_b: CassetteSide,
    pub current_side: Side,
    /// Fixed tape length in total minutes across both sides for blank/recording cassettes
    /// (e.g. `46`, `60`, `90`, `120`). `0` means automatic length matching its tracks.
    pub tape_minutes: u32,
    /// Simulates the physical write-protect tab on top of a cassette:
    /// `true` = read-only (default for music cassettes), `false` = writable (default for blank cassettes).
    pub write_protected: bool,
    /// Optional explicit `(row, col)` shelf coordinate in the gallery grid (`None` = automatic dense order).
    pub shelf_pos: Option<(usize, usize)>,
    /// Optional single-level folder id if this cassette is grouped inside a shelf folder.
    pub folder_id: Option<String>,
}

impl Cassette {
    /// Standard retail blank cassette lengths (total minutes across Side A + Side B).
    pub const BLANK_TAPE_LENGTHS: &'static [u32] = &[46, 60, 90, 120];

    /// Creates a blank cassette (C46 / C60 / C90 / C120) pre-filled with half that length of blank tape on each side.
    pub fn create_blank(minutes: u32, design: CassetteDesignModel) -> Self {
        let mins = minutes.max(1);
        let mut side_a = CassetteSide::new(Side::A);
        let mut side_b = CassetteSide::new(Side::B);
        side_a.header_line = format!("C{mins}");
        side_b.header_line = format!("C{mins}");
        let mut cassette = Self {
            design,
            side_a,
            side_b,
            current_side: Side::A,
            tape_minutes: mins,
            write_protected: false,
            shelf_pos: None,
            folder_id: None,
        };
        cassette.balance_blank_tape();
        cassette
    }

    /// Creates a new cassette by balancing tracks across Side A and Side B by duration (matches Java constructor).
    pub fn from_balanced_tracks(tracks: Vec<TrackMetadata>, design: CassetteDesignModel) -> Self {
        let mut queue: VecDeque<TrackMetadata> = tracks.into();
        let mut side_a = CassetteSide::new(Side::A);
        let mut side_b = CassetteSide::new(Side::B);

        while !queue.is_empty() {
            if side_a.duration_seconds() <= side_b.duration_seconds() {
                if let Some(t) = queue.pop_front() {
                    side_a.tracks.push(Track::Audio(t));
                }
            } else if let Some(t) = queue.pop_back() {
                side_b.tracks.insert(0, Track::Audio(t));
            }
        }

        let mut cassette = Self {
            design,
            side_a,
            side_b,
            current_side: Side::A,
            tape_minutes: 0,
            write_protected: true,
            shelf_pos: None,
            folder_id: None,
        };
        cassette.balance_blank_tape();
        cassette.side_a.auto_write_printed_text();
        cassette.side_b.auto_write_printed_text();
        cassette
    }

    /// Creates a cassette with explicit Side A and Side B track lists (e.g. from JSON or paired playlists).
    pub fn from_sides(
        tracks_a: Vec<TrackMetadata>,
        tracks_b: Vec<TrackMetadata>,
        design: CassetteDesignModel,
    ) -> Self {
        let mut side_a = CassetteSide::new(Side::A);
        let mut side_b = CassetteSide::new(Side::B);
        side_a.tracks = tracks_a.into_iter().map(Track::Audio).collect();
        side_b.tracks = tracks_b.into_iter().map(Track::Audio).collect();

        let mut cassette = Self {
            design,
            side_a,
            side_b,
            current_side: Side::A,
            tape_minutes: 0,
            write_protected: true,
            shelf_pos: None,
            folder_id: None,
        };
        cassette.balance_blank_tape();
        cassette.side_a.auto_write_printed_text();
        cassette.side_b.auto_write_printed_text();
        cassette
    }

    /// Pads both sides with trailing blank magnetic tape so they share equal physical length
    /// (preserving any leading/interior blank sections created by mid-tape recordings,
    /// and respecting `tape_minutes` for blank cassettes as long as recordings fit).
    pub fn balance_blank_tape(&mut self) {
        for side in [&mut self.side_a, &mut self.side_b] {
            while side.tracks.last().is_some_and(Track::is_blank) {
                side.tracks.pop();
            }
        }

        let dur_a = self.side_a.duration_seconds();
        let dur_b = self.side_b.duration_seconds();
        let target_side_secs = dur_a.max(dur_b).max(self.tape_minutes as f64 * 30.0);

        for side in [&mut self.side_a, &mut self.side_b] {
            let diff = (target_side_secs - side.duration_seconds()).max(0.0);
            let blank_frames = (diff / BLANK_FRAME_SECONDS).round() as u32;
            if blank_frames > 0 {
                side.tracks.push(Track::Blank {
                    total_frame_count: blank_frames,
                });
            }
        }

        self.side_a.refresh_quality_from_tracks();
        self.side_b.refresh_quality_from_tracks();
        let max_a = self.side_a.total_frame_count();
        let max_b = self.side_b.total_frame_count();
        self.side_a.current_frame = self.side_a.current_frame.min(max_a);
        self.side_b.current_frame = self.side_b.current_frame.min(max_b);
    }

    /// Simulates real magnetic tape recording: overwrites `[start_seconds, start_seconds + rec_dur]`
    /// on `side_id` non-destructively by splitting/truncating any overlapping track descriptors
    /// (`clip_start_seconds` + `track_length`) while leaving all original audio files on disk untouched.
    /// Positions the tape head right at the end of the newly recorded segment.
    pub fn overwrite_recording_at(
        &mut self,
        side_id: Side,
        start_seconds: f64,
        recording: TrackMetadata,
    ) {
        const EPS: f64 = 0.03;
        let start_sec = start_seconds.max(0.0);
        let rec_dur = recording.track_length.max(BLANK_FRAME_SECONDS);
        let end_sec = start_sec + rec_dur;

        let old_tracks = std::mem::take(&mut self.side_mut(side_id).tracks);
        let mut raw_tracks: Vec<Track> = Vec::with_capacity(old_tracks.len() + 2);
        let mut inserted = false;
        let mut cursor = 0.0;

        let slice_track = |track: &Track, offset: f64, dur: f64| -> Option<Track> {
            if dur <= EPS {
                return None;
            }
            match track {
                Track::Audio(meta) => Some(Track::Audio(meta.slice(offset, dur))),
                Track::Blank { .. } => {
                    let frames = (dur / BLANK_FRAME_SECONDS).round() as u32;
                    (frames > 0).then_some(Track::Blank {
                        total_frame_count: frames,
                    })
                }
            }
        };

        for track in &old_tracks {
            let dur = track.duration_seconds();
            let t_start = cursor;
            let t_end = cursor + dur;
            cursor = t_end;

            if t_end <= start_sec + EPS {
                // Entirely before recording window
                raw_tracks.push(track.clone());
            } else if t_start >= end_sec - EPS {
                // Entirely after recording window
                if !inserted {
                    raw_tracks.push(Track::Audio(recording.clone()));
                    inserted = true;
                }
                raw_tracks.push(track.clone());
            } else {
                // Overlaps [start_sec, end_sec]
                if t_start < start_sec - EPS {
                    if let Some(left) = slice_track(track, 0.0, start_sec - t_start) {
                        raw_tracks.push(left);
                    }
                }
                if !inserted {
                    raw_tracks.push(Track::Audio(recording.clone()));
                    inserted = true;
                }
                if t_end > end_sec + EPS {
                    if let Some(right) = slice_track(track, end_sec - t_start, t_end - end_sec) {
                        raw_tracks.push(right);
                    }
                }
            }
        }

        if !inserted {
            if start_sec > cursor + EPS {
                let gap_frames = ((start_sec - cursor) / BLANK_FRAME_SECONDS).round() as u32;
                if gap_frames > 0 {
                    raw_tracks.push(Track::Blank {
                        total_frame_count: gap_frames,
                    });
                }
            }
            raw_tracks.push(Track::Audio(recording));
        }

        // Coalesce any adjacent Blank tracks cleanly
        let mut merged: Vec<Track> = Vec::with_capacity(raw_tracks.len());
        for t in raw_tracks {
            if let (Some(Track::Blank { total_frame_count: prev }), Track::Blank { total_frame_count: next }) =
                (merged.last_mut(), &t)
            {
                *prev = prev.saturating_add(*next);
            } else {
                merged.push(t);
            }
        }

        self.side_mut(side_id).tracks = merged;
        self.balance_blank_tape();
        let end_frame = self.side(side_id).frame_at_seconds(end_sec);
        self.side_mut(side_id).set_current_frame(end_frame);
    }

    pub fn side(&self, side: Side) -> &CassetteSide {
        match side {
            Side::A => &self.side_a,
            Side::B => &self.side_b,
        }
    }

    pub fn side_mut(&mut self, side: Side) -> &mut CassetteSide {
        match side {
            Side::A => &mut self.side_a,
            Side::B => &mut self.side_b,
        }
    }

    pub fn current_side_ref(&self) -> &CassetteSide {
        self.side(self.current_side)
    }

    pub fn current_side_mut(&mut self) -> &mut CassetteSide {
        self.side_mut(self.current_side)
    }

    pub fn total_frame_count(&self) -> u32 {
        self.current_side_ref().total_frame_count()
    }

    pub fn current_frame(&self) -> u32 {
        self.current_side_ref().current_frame
    }

    pub fn set_current_frame(&mut self, frame: u32) {
        self.current_side_mut().set_current_frame(frame);
    }

    pub fn progress(&self) -> f64 {
        self.current_side_ref().progress()
    }

    pub fn set_progress(&mut self, progress: f64) {
        let total = self.total_frame_count();
        let frame = (progress.clamp(0.0, 1.0) * total as f64).round() as u32;
        self.set_current_frame(frame);
    }

    /// Turns the cassette over while preserving the physical position along the magnetic tape.
    pub fn reverse(&mut self) {
        let played = self.current_side_ref().position_seconds();
        self.current_side = self.current_side.reverse();
        let dur = self.current_side_ref().duration_seconds();
        let target_secs = (dur - played).max(0.0);
        let target_frame = self.current_side_ref().frame_at_seconds(target_secs);
        self.set_current_frame(target_frame);
    }

    pub fn set_current_side(&mut self, side: Side) {
        if self.current_side != side {
            self.reverse();
        }
    }

    /// Physical tape progress normalized for Side A (`0.0` = full on left, `1.0` = full on right),
    /// continuous across flips so the 3D tape packs match physically on both sides.
    pub fn physical_progress_side_a(&self) -> f32 {
        let p = self.progress() as f32;
        match self.current_side {
            Side::A => p,
            Side::B => 1.0 - p,
        }
    }

    /// Standard cassette tape length label (`C-46`, `C-60`, `C-90`, `C-120`) based on total dual-side minutes.
    pub fn tape_length_minutes(&self) -> u32 {
        let total_mins = ((self.side_a.duration_seconds() + self.side_b.duration_seconds()) / 60.0)
            .ceil() as u32;
        if self.tape_minutes > 0 && total_mins <= self.tape_minutes + 1 {
            return self.tape_minutes;
        }
        if total_mins <= 46 {
            46
        } else if total_mins <= 60 {
            60
        } else if total_mins <= 90 {
            90
        } else {
            120
        }
    }

    /// Display name of the cassette: Side A header line if non-empty, else Side B, else empty.
    pub fn display_name(&self) -> &str {
        if !self.side_a.header_line.trim().is_empty() {
            self.side_a.header_line.trim()
        } else {
            self.side_b.header_line.trim()
        }
    }

    /// Returns the cassette's primary artist if tracks share a dominant artist tag (ignoring
    /// generic placeholders like "Various Artists" / "Unknown"), falling back to the `"Artist - Album"`
    /// prefix of `display_name()` when track artist tags are empty.
    pub fn primary_artist(&self) -> Option<String> {
        let is_generic = |folded: &str| {
            folded.is_empty()
                || folded == "various artists"
                || folded == "various"
                || folded == "unknown"
                || folded == "unknown artist"
                || folded == "va"
        };

        let mut counts: HashMap<String, (usize, String)> = HashMap::new();
        let mut total_tagged = 0usize;
        for track in self.side_a.audio_tracks().chain(self.side_b.audio_tracks()) {
            let trimmed = track.artist.trim();
            let folded = crate::search::fold_text(trimmed);
            if is_generic(&folded) {
                continue;
            }
            total_tagged += 1;
            counts
                .entry(folded)
                .and_modify(|(cnt, _)| *cnt += 1)
                .or_insert_with(|| (1, trimmed.to_string()));
        }

        if total_tagged > 0 {
            if let Some((_, (best_cnt, best_name))) =
                counts.into_iter().max_by_key(|(_, (cnt, _))| *cnt)
            {
                if best_cnt * 4 >= total_tagged * 3 {
                    return Some(best_name);
                }
            }
            return None;
        }

        // Fallback: parse "Artist - Album" from the cassette's display name
        let name = self.display_name();
        if let Some((prefix, _)) = name.split_once(" - ") {
            let trimmed = prefix.trim();
            let folded = crate::search::fold_text(trimmed);
            if !is_generic(&folded) {
                return Some(trimmed.to_string());
            }
        }
        None
    }

    /// Replaces moved/converted file paths on both sides. Returns count of updated tracks.
    pub fn relocate(&mut self, moved: &HashMap<PathBuf, PathBuf>) -> usize {
        let mut changed = 0;
        for side in [&mut self.side_a, &mut self.side_b] {
            for track in &mut side.tracks {
                if let Track::Audio(meta) = track {
                    if let Some(new_path) = moved.get(&meta.file) {
                        meta.file = new_path.clone();
                        changed += 1;
                    }
                }
            }
        }
        changed
    }

    /// Computes target frame for track search (`direction`: `+1` next track, `-1` start of current or previous track).
    pub fn track_search_target(&self, direction: i32) -> Option<u32> {
        let side = self.current_side_ref();
        let (cur_idx, _, local_frame) = side.current_track()?;
        if direction > 0 {
            for idx in (cur_idx + 1)..side.tracks.len() {
                if !side.tracks[idx].is_blank() {
                    return Some(side.track_start_frame(idx));
                }
            }
            None
        } else {
            // If more than ~2 seconds into the current audio track, jump to its start; otherwise previous track.
            let two_sec_frames = (2.0 / side.tracks[cur_idx].frame_seconds()).round() as u32;
            if !side.tracks[cur_idx].is_blank() && local_frame > two_sec_frames {
                return Some(side.track_start_frame(cur_idx));
            }
            for idx in (0..cur_idx).rev() {
                if !side.tracks[idx].is_blank() {
                    return Some(side.track_start_frame(idx));
                }
            }
            Some(0)
        }
    }
}
