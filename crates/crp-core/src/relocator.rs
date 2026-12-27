use crate::model::track::is_audio_file;
use crate::model::{Cassette, Side};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Debug, Clone, Default)]
pub struct RelocateSearchResult {
    pub found: HashMap<PathBuf, PathBuf>,
    pub ambiguous: Vec<PathBuf>,
}

/// Returns all unique missing audio file paths across all cassettes, preserving library order.
pub fn list_missing_files(cassettes: &[Cassette]) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    let mut missing = Vec::new();
    for cassette in cassettes {
        for side in Side::BOTH {
            for meta in cassette.side(side).audio_tracks() {
                if !meta.file.is_file() && seen.insert(meta.file.clone()) {
                    missing.push(meta.file.clone());
                }
            }
        }
    }
    missing
}

fn stem_lower(path: &Path) -> String {
    path.file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default()
}

fn name_lower(path: &Path) -> String {
    path.file_name()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default()
}

fn choose_candidate(missing: &Path, candidates: &[PathBuf]) -> Option<PathBuf> {
    if candidates.is_empty() {
        return None;
    }
    if candidates.len() == 1 {
        return Some(candidates[0].clone());
    }
    let old_folder = missing
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|s| s.to_str())
        .unwrap_or("");
    let mut chosen: Option<&PathBuf> = None;
    for cand in candidates {
        let folder = cand
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .unwrap_or("");
        if folder == old_folder {
            if chosen.is_some() {
                return None;
            }
            chosen = Some(cand);
        }
    }
    chosen.cloned()
}

/// Scans `root` recursively to relocate missing files by exact filename first, then by stem (format conversion).
pub fn search_relocations(missing: &[PathBuf], root: &Path) -> RelocateSearchResult {
    let mut by_name: HashMap<String, Vec<PathBuf>> = HashMap::new();
    let mut by_stem: HashMap<String, Vec<PathBuf>> = HashMap::new();

    for entry in WalkDir::new(root).into_iter().filter_map(Result::ok) {
        let path = entry.path();
        if entry.file_type().is_file() && is_audio_file(path) {
            by_name
                .entry(name_lower(path))
                .or_default()
                .push(path.to_path_buf());
            by_stem
                .entry(stem_lower(path))
                .or_default()
                .push(path.to_path_buf());
        }
    }

    let mut res = RelocateSearchResult::default();
    for file in missing {
        let candidates = by_name
            .get(&name_lower(file))
            .or_else(|| by_stem.get(&stem_lower(file)));
        if let Some(cands) = candidates {
            if let Some(chosen) = choose_candidate(file, cands) {
                res.found.insert(file.clone(), chosen);
            } else {
                res.ambiguous.push(file.clone());
            }
        }
    }
    res
}

/// Applies relocated paths across all cassettes, returning the number of updated tracks.
pub fn apply_relocations(cassettes: &mut [Cassette], moved: &HashMap<PathBuf, PathBuf>) -> usize {
    cassettes.iter_mut().map(|c| c.relocate(moved)).sum()
}
