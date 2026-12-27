use crate::model::track::{is_audio_file, is_playlist_file};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

/// Reads an `.m3u` / `.m3u8` playlist, returning local audio files and any skipped entries.
pub fn read_playlist(playlist: &Path) -> std::io::Result<(Vec<PathBuf>, Vec<String>)> {
    let file = File::open(playlist)?;
    let reader = BufReader::new(file);
    let base_dir = playlist
        .canonicalize()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .or_else(|| playlist.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));

    let mut files = Vec::new();
    let mut skipped = Vec::new();

    for (idx, line) in reader.lines().enumerate() {
        let mut line = line?;
        if idx == 0 {
            if let Some(stripped) = line.strip_prefix('\u{FEFF}') {
                line = stripped.to_string();
            }
        }
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        let candidate = if trimmed.len() >= 5 && trimmed[..5].eq_ignore_ascii_case("file:") {
            match parse_file_uri(trimmed) {
                Some(p) => p,
                None => {
                    skipped.push(trimmed.to_string());
                    continue;
                }
            }
        } else if trimmed.contains("://") {
            skipped.push(trimmed.to_string());
            continue;
        } else {
            let p = PathBuf::from(trimmed);
            if p.is_absolute() {
                p
            } else {
                base_dir.join(p)
            }
        };

        if candidate.is_file() && is_audio_file(&candidate) {
            files.push(candidate);
        } else {
            skipped.push(trimmed.to_string());
        }
    }

    Ok((files, skipped))
}

fn parse_file_uri(uri: &str) -> Option<PathBuf> {
    let rest = uri
        .strip_prefix("file:///")
        .or_else(|| uri.strip_prefix("FILE:///"))
        .or_else(|| uri.strip_prefix("file://"))?;
    let decoded = percent_decode(rest);
    #[cfg(windows)]
    {
        let p = decoded.replace('/', "\\");
        Some(PathBuf::from(p))
    }
    #[cfg(not(windows))]
    {
        if decoded.starts_with('/') {
            Some(PathBuf::from(decoded))
        } else {
            Some(PathBuf::from(format!("/{decoded}")))
        }
    }
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(b) = u8::from_str_radix(hex, 16) {
                    out.push(b);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Expands a mixed list of files and playlists into audio files.
pub fn expand_paths(paths: &[PathBuf]) -> std::io::Result<(Vec<PathBuf>, Vec<String>)> {
    let mut result = Vec::new();
    let mut skipped = Vec::new();
    for path in paths {
        if is_playlist_file(path) {
            let (mut f, mut s) = read_playlist(path)?;
            result.append(&mut f);
            skipped.append(&mut s);
        } else if path.is_file() && is_audio_file(path) {
            result.push(path.clone());
        }
    }
    Ok((result, skipped))
}

/// Finds the sibling playlist for paired `"Mix - Side A.m3u8"` / `"Mix - Side B.m3u8"` files.
pub fn find_other_side_playlist(playlist: &Path) -> Option<PathBuf> {
    let name = playlist.file_name()?.to_str()?;
    let dot = name.rfind('.')?;
    if dot < 2 {
        return None;
    }
    let prefix = &name[..dot];
    let mut chars = prefix.chars().rev();
    let side = chars.next()?;
    let before = chars.next()?;
    if (side != 'A' && side != 'B') || before.is_alphanumeric() {
        return None;
    }
    let other_side = if side == 'A' { 'B' } else { 'A' };
    let stem_without_side = &prefix[..prefix.len() - side.len_utf8()];
    let other_name = format!("{stem_without_side}{other_side}{}", &name[dot..]);
    let other_path = playlist.with_file_name(other_name);
    other_path.is_file().then_some(other_path)
}

/// Extracts clean cassette name from a playlist filename (`"Mix - Side A.m3u8"` -> `"Mix"`).
pub fn cassette_name_from_playlist(playlist: &Path) -> String {
    let mut name = playlist
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Mixtape")
        .to_string();

    let has_side_suffix = {
        let mut chars = name.chars().rev();
        match (chars.next(), chars.next()) {
            (Some('A' | 'B'), Some(prev)) => !prev.is_alphanumeric(),
            _ => false,
        }
    };

    if find_other_side_playlist(playlist).is_some() || has_side_suffix {
        name.pop();
        name = name.trim_end_matches(|c: char| c.is_whitespace() || c == '_' || c == '-').to_string();
        let lower = name.to_ascii_lowercase();
        if lower.ends_with("side") {
            name.truncate(name.len() - 4);
        } else if lower.ends_with("seite") {
            name.truncate(name.len() - 5);
        }
        name = name.trim_end_matches(|c: char| c.is_whitespace() || c == '_' || c == '-').to_string();
    }

    name.trim().to_string()
}

/// Recursively collects all local audio files inside `dir`, sorted cleanly by relative path.
pub fn collect_all_audio_in_dir(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = walkdir::WalkDir::new(dir)
        .follow_links(true)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file() && is_audio_file(e.path()))
        .map(|e| e.into_path())
        .collect();
    files.sort_by(|a, b| {
        a.to_string_lossy()
            .to_ascii_lowercase()
            .cmp(&b.to_string_lossy().to_ascii_lowercase())
    });
    files
}

/// Groups a dropped/selected folder into one or more `(folder_name, tracks)` cassettes:
/// - If `dir` directly contains audio files, returns a single cassette with all audio files in `dir` (recursively).
/// - If `dir` has no direct audio files at root, creates one cassette per immediate subfolder that contains audio.
pub fn collect_folder_cassettes(dir: &Path) -> Vec<(String, Vec<PathBuf>)> {
    let mut direct_audio = Vec::new();
    let mut subdirs = Vec::new();

    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.filter_map(Result::ok) {
            let p = entry.path();
            if p.is_file() && is_audio_file(&p) {
                direct_audio.push(p);
            } else if p.is_dir() {
                subdirs.push(p);
            }
        }
    }

    let dir_name = dir
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("Mixtape")
        .to_string();

    if !direct_audio.is_empty() || subdirs.is_empty() {
        let all = collect_all_audio_in_dir(dir);
        if all.is_empty() {
            Vec::new()
        } else {
            vec![(dir_name, all)]
        }
    } else {
        subdirs.sort_by(|a, b| {
            a.to_string_lossy()
                .to_ascii_lowercase()
                .cmp(&b.to_string_lossy().to_ascii_lowercase())
        });
        let mut groups = Vec::new();
        for sub in subdirs {
            let tracks = collect_all_audio_in_dir(&sub);
            if !tracks.is_empty() {
                let name = sub
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Mixtape")
                    .to_string();
                groups.push((name, tracks));
            }
        }
        groups
    }
}
