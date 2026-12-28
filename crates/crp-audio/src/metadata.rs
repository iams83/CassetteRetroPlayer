use crp_core::model::{BLANK_FRAME_SECONDS, FRAME_SAMPLES, TrackMetadata};
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::Accessor;
use std::fs::File;
use std::path::Path;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

/// Reads track tags and audio header metadata natively using `lofty` with `symphonia` fallback.
pub fn probe_track_metadata(path: &Path) -> Option<TrackMetadata> {
    if !path.is_file() {
        return None;
    }

    let mut artist = String::new();
    let mut album = String::new();
    let mut title = String::new();
    let mut year = String::new();
    let mut bitrate = String::new();
    let mut channels = String::new();
    let mut duration_secs = 0.0f64;
    let mut sample_rate = 44_100u32;

    if let Ok(tagged) = Probe::open(path).and_then(|p| p.read()) {
        if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
            artist = tag.artist().map(|s| s.trim().to_string()).unwrap_or_default();
            album = tag.album().map(|s| s.trim().to_string()).unwrap_or_default();
            title = tag.title().map(|s| s.trim().to_string()).unwrap_or_default();
            year = tag.year().map(|y| y.to_string()).unwrap_or_default();
        }
        let props = tagged.properties();
        duration_secs = props.duration().as_secs_f64();
        if let Some(sr) = props.sample_rate() {
            if sr > 0 {
                sample_rate = sr;
            }
        }
        if let Some(ch) = props.channels() {
            channels = match ch {
                1 => "Mono".to_string(),
                2 => "Stereo".to_string(),
                n => format!("{n} channels"),
            };
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        if matches!(ext.as_str(), "flac" | "wav" | "aif" | "aiff" | "alac" | "ape" | "wv") {
            bitrate = "Lossless".to_string();
        } else if let Some(br) = props.audio_bitrate() {
            if br > 0 {
                bitrate = format!("{br} Kbps");
            }
        }
    }

    // Fallback to Symphonia if lofty couldn't determine duration or channels.
    if duration_secs <= 0.0 {
        if let Some((dur, sr, ch)) = probe_with_symphonia(path) {
            duration_secs = dur;
            if sr > 0 {
                sample_rate = sr;
            }
            if channels.is_empty() && ch > 0 {
                channels = match ch {
                    1 => "Mono".to_string(),
                    2 => "Stereo".to_string(),
                    n => format!("{n} channels"),
                };
            }
        }
    }

    if duration_secs <= 0.0 {
        return crate::ffmpeg::probe_with_ffprobe(path);
    }

    if title.is_empty() {
        title = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Unknown")
            .to_string();
    }
    if channels.is_empty() {
        channels = "Stereo".to_string();
    }
    if bitrate.is_empty() {
        bitrate = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("AUDIO")
            .to_ascii_uppercase();
    }

    let eff_rate = if sample_rate == 44_100 || sample_rate == 48_000 {
        sample_rate
    } else {
        48_000
    };
    let frame_time = FRAME_SAMPLES as f64 / eff_rate as f64;
    let total_frame_count = ((duration_secs / frame_time.max(BLANK_FRAME_SECONDS * 0.5)).ceil() as u32).max(1);

    Some(TrackMetadata {
        file: path.to_path_buf(),
        artist,
        album,
        year,
        title,
        bitrate,
        channels,
        track_length: duration_secs,
        total_frame_count,
        clip_start_seconds: 0.0,
    })
}

fn probe_with_symphonia(path: &Path) -> Option<(f64, u32, usize)> {
    let file = File::open(path).ok()?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .ok()?;
    let track = probed.format.default_track()?;
    let params = &track.codec_params;
    let sr = params.sample_rate.unwrap_or(44_100);
    let ch = params.channels.map(|c| c.count()).unwrap_or(2);
    let duration = match (params.n_frames, params.time_base) {
        (Some(n), Some(tb)) => {
            let t = tb.calc_time(n);
            t.seconds as f64 + t.frac
        }
        (Some(n), None) if sr > 0 => n as f64 / sr as f64,
        _ => return None,
    };
    Some((duration, sr, ch))
}
