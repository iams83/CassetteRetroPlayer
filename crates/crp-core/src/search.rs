use crate::model::{Cassette, Side, Track};
use unicode_normalization::UnicodeNormalization;

#[derive(Debug, Clone, PartialEq)]
pub struct SearchHit {
    pub cassette_index: usize,
    pub side: Side,
    pub track_index: usize,
    pub artist: String,
    pub title: String,
    pub cassette_name: String,
    pub start_seconds: f64,
}

impl SearchHit {
    pub fn track_text(&self) -> String {
        if self.artist.is_empty() {
            self.title.clone()
        } else {
            format!("{} - {}", self.artist, self.title)
        }
    }

    pub fn place_text(&self) -> String {
        let secs = (self.start_seconds + 1e-6).floor() as u64;
        format!(
            "{}  ·  {}  ·  {:02}:{:02}",
            self.cassette_name,
            self.side.as_str(),
            secs / 60,
            secs % 60
        )
    }
}

/// Lowercases, removes combining diacritics (`"Björk"` -> `"bjork"`), and folds `"ß"` -> `"ss"`.
pub fn fold_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.nfd() {
        if unicode_normalization::char::is_combining_mark(ch) {
            continue;
        }
        if ch == 'ß' {
            out.push_str("ss");
        } else {
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
        }
    }
    out
}

/// Returns true if `query` is empty or at least one audio track on either side of `cassette`
/// matches every whitespace-separated word (accent- and case-insensitive).
pub fn cassette_matches_query(cassette: &Cassette, query: &str) -> bool {
    let words: Vec<String> = fold_text(query)
        .split_whitespace()
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect();
    if words.is_empty() {
        return true;
    }

    let cassette_name = cassette.display_name();
    for side_id in Side::BOTH {
        for meta in cassette.side(side_id).audio_tracks() {
            let stem = meta
                .file
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("");
            let haystack = fold_text(&format!(
                "{} {} {} {} {}",
                meta.artist.trim(),
                meta.title.trim(),
                meta.album.trim(),
                stem,
                cassette_name
            ));
            if words.iter().all(|w| haystack.contains(w.as_str())) {
                return true;
            }
        }
    }
    false
}

/// Searches tracks inside a single cassette (Side A & Side B); every whitespace-separated word
/// must match artist, title, album, or file stem (accent- and case-insensitive).
pub fn find_tracks_in_cassette(
    cassette: &Cassette,
    cassette_index: usize,
    query: &str,
    limit: usize,
) -> Vec<SearchHit> {
    let words: Vec<String> = fold_text(query)
        .split_whitespace()
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect();
    if words.is_empty() || limit == 0 {
        return Vec::new();
    }

    let cassette_name = cassette.display_name().to_string();
    let mut hits = Vec::new();
    for side_id in Side::BOTH {
        let side = cassette.side(side_id);
        let mut start = 0.0;
        for (t_idx, track) in side.tracks.iter().enumerate() {
            let len = track.duration_seconds();
            if let Track::Audio(meta) = track {
                let stem = meta
                    .file
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("");
                let artist = meta.artist.trim();
                let title = meta.title.trim();
                let album = meta.album.trim();
                let haystack = fold_text(&format!("{artist} {title} {album} {stem}"));
                if words.iter().all(|w| haystack.contains(w.as_str())) {
                    hits.push(SearchHit {
                        cassette_index,
                        side: side_id,
                        track_index: t_idx,
                        artist: if title.is_empty() {
                            String::new()
                        } else {
                            artist.to_string()
                        },
                        title: if title.is_empty() {
                            stem.to_string()
                        } else {
                            title.to_string()
                        },
                        cassette_name: cassette_name.clone(),
                        start_seconds: start,
                    });
                    if hits.len() >= limit {
                        return hits;
                    }
                }
            }
            start += len;
        }
    }
    hits
}

/// Searches all cassettes in memory; every whitespace-separated word must match artist, title,
/// album, file stem, or cassette name.
pub fn find_tracks(cassettes: &[Cassette], query: &str, limit: usize) -> Vec<SearchHit> {
    let words: Vec<String> = fold_text(query)
        .split_whitespace()
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect();
    if words.is_empty() || limit == 0 {
        return Vec::new();
    }

    let mut hits = Vec::new();
    for (c_idx, cassette) in cassettes.iter().enumerate() {
        let cassette_name = cassette.display_name().to_string();
        for side_id in Side::BOTH {
            let side = cassette.side(side_id);
            let mut start = 0.0;
            for (t_idx, track) in side.tracks.iter().enumerate() {
                let len = track.duration_seconds();
                if let Track::Audio(meta) = track {
                    let stem = meta
                        .file
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("");
                    let artist = meta.artist.trim();
                    let title = meta.title.trim();
                    let album = meta.album.trim();
                    let haystack = fold_text(&format!(
                        "{artist} {title} {album} {stem} {cassette_name}"
                    ));
                    if words.iter().all(|w| haystack.contains(w.as_str())) {
                        hits.push(SearchHit {
                            cassette_index: c_idx,
                            side: side_id,
                            track_index: t_idx,
                            artist: if title.is_empty() {
                                String::new()
                            } else {
                                artist.to_string()
                            },
                            title: if title.is_empty() {
                                stem.to_string()
                            } else {
                                title.to_string()
                            },
                            cassette_name: cassette_name.clone(),
                            start_seconds: start,
                        });
                        if hits.len() >= limit {
                            return hits;
                        }
                    }
                }
                start += len;
            }
        }
    }
    hits
}
