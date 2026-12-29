use crossbeam_channel::{Receiver, Sender, unbounded};
use directories::ProjectDirs;
use ebur128::{EbuR128, Mode};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::UNIX_EPOCH;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

/// Target integrated loudness in LUFS (balanced modern deck level without clipping).
const TARGET_LUFS: f64 = -16.0;
/// Maximum allowed peak in linear amplitude (-1 dBTP).
const MAX_TRUE_PEAK_LINEAR: f64 = 0.89125;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CachedEntry {
    mtime_secs: u64,
    size: u64,
    gain_linear: f32,
}

/// Background EBU R 128 loudness manager with persistent disk cache.
pub struct LoudnessManager {
    cache: Arc<Mutex<HashMap<PathBuf, CachedEntry>>>,
    pending: Arc<Mutex<HashSet<PathBuf>>>,
    batch_total: Arc<AtomicUsize>,
    batch_done: Arc<AtomicUsize>,
    tx: Sender<PathBuf>,
    cache_path: PathBuf,
}

impl LoudnessManager {
    pub fn start() -> Self {
        let cache_path = ProjectDirs::from("io", "cassetteplayer", "CassetteRetroPlayer")
            .map(|d| d.cache_dir().join("loudness.json"))
            .unwrap_or_else(|| PathBuf::from("loudness-cache.json"));

        let initial_map: HashMap<PathBuf, CachedEntry> = fs::read_to_string(&cache_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();

        let cache = Arc::new(Mutex::new(initial_map));
        let pending = Arc::new(Mutex::new(HashSet::<PathBuf>::new()));
        let batch_total = Arc::new(AtomicUsize::new(0));
        let batch_done = Arc::new(AtomicUsize::new(0));
        let (tx, rx) = unbounded::<PathBuf>();

        let cache_bg = Arc::clone(&cache);
        let pending_bg = Arc::clone(&pending);
        let total_bg = Arc::clone(&batch_total);
        let done_bg = Arc::clone(&batch_done);
        let save_path = cache_path.clone();

        let _ = thread::Builder::new()
            .name("crp-loudness".into())
            .spawn(move || worker_loop(rx, cache_bg, pending_bg, total_bg, done_bg, save_path));

        Self {
            cache,
            pending,
            batch_total,
            batch_done,
            tx,
            cache_path,
        }
    }

    pub fn cache_path(&self) -> &Path {
        &self.cache_path
    }

    /// Returns linear loudness gain if already measured, or `1.0` while queueing background measurement.
    pub fn gain_or_queue(&self, path: &Path, enabled: bool) -> f32 {
        if !enabled || !path.is_file() {
            return 1.0;
        }
        let Some((mtime, size)) = file_stamp(path) else {
            return 1.0;
        };
        if let Ok(guard) = self.cache.lock() {
            if let Some(entry) = guard.get(path) {
                if entry.mtime_secs == mtime && entry.size == size {
                    return entry.gain_linear;
                }
            }
        }
        if let Ok(mut p) = self.pending.lock() {
            if p.insert(path.to_path_buf()) {
                self.batch_total.fetch_add(1, Ordering::Relaxed);
                let _ = self.tx.send(path.to_path_buf());
            }
        }
        1.0
    }

    pub fn queue_many(&self, paths: impl IntoIterator<Item = PathBuf>) {
        for p in paths {
            let _ = self.gain_or_queue(&p, true);
        }
    }

    pub fn pending_count(&self) -> usize {
        self.pending.lock().map(|p| p.len()).unwrap_or(0)
    }

    /// Returns `Some((completed, total))` while background EBU R 128 scanning is active.
    pub fn progress(&self) -> Option<(usize, usize)> {
        let pending = self.pending_count();
        if pending == 0 {
            return None;
        }
        let done = self.batch_done.load(Ordering::Relaxed);
        let total = self.batch_total.load(Ordering::Relaxed).max(done + pending);
        Some((done.min(total), total))
    }
}

fn file_stamp(path: &Path) -> Option<(u64, u64)> {
    let meta = fs::metadata(path).ok()?;
    let mtime = meta
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_secs();
    Some((mtime, meta.len()))
}

fn worker_loop(
    rx: Receiver<PathBuf>,
    cache: Arc<Mutex<HashMap<PathBuf, CachedEntry>>>,
    pending: Arc<Mutex<HashSet<PathBuf>>>,
    batch_total: Arc<AtomicUsize>,
    batch_done: Arc<AtomicUsize>,
    save_path: PathBuf,
) {
    let mut dirty = 0usize;
    while let Ok(path) = rx.recv() {
        if let Some((mtime, size)) = file_stamp(&path) {
            if let Some(gain) = measure_file_gain(&path) {
                if let Ok(mut guard) = cache.lock() {
                    guard.insert(
                        path.clone(),
                        CachedEntry {
                            mtime_secs: mtime,
                            size,
                            gain_linear: gain,
                        },
                    );
                }
                dirty += 1;
            }
        }
        let now_empty = if let Ok(mut p) = pending.lock() {
            p.remove(&path);
            p.is_empty()
        } else {
            false
        };
        if now_empty {
            batch_total.store(0, Ordering::Relaxed);
            batch_done.store(0, Ordering::Relaxed);
        } else {
            batch_done.fetch_add(1, Ordering::Relaxed);
        }
        if dirty >= 4 || rx.is_empty() {
            if dirty > 0 {
                persist_cache(&cache, &save_path);
                dirty = 0;
            }
        }
    }
}

fn persist_cache(cache: &Arc<Mutex<HashMap<PathBuf, CachedEntry>>>, save_path: &Path) {
    if let Some(parent) = save_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(guard) = cache.lock() {
        if let Ok(json) = serde_json::to_string(&*guard) {
            let _ = fs::write(save_path, json);
        }
    }
}

/// Computes linear EBU R 128 loudness gain for an audio file (`symphonia` native + `ffmpeg` fallback for Opus/WMA/etc.).
pub fn measure_file_gain(path: &Path) -> Option<f32> {
    if let Some(g) = measure_with_symphonia(path) {
        return Some(g);
    }
    // Fallback for Opus / WMA / APE / WavPack via ffmpeg pipe
    let mut dec = crate::ffmpeg::FfmpegPipeDecoder::open(path, 0.0, 48_000).ok()?;
    let mut meter = EbuR128::new(2, 48_000, Mode::I | Mode::SAMPLE_PEAK).ok()?;
    let mut buf = Vec::with_capacity(8192);
    while dec.next_stereo_chunk(&mut buf).unwrap_or(false) {
        if !buf.is_empty() {
            let _ = meter.add_frames_f32(&buf);
            buf.clear();
        }
    }
    finalize_ebur128_gain(&meter, 2)
}

fn measure_with_symphonia(path: &Path) -> Option<f32> {
    let file = fs::File::open(path).ok()?;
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
    let mut format = probed.format;
    let track = format.default_track()?;
    let track_id = track.id;
    let sr = track.codec_params.sample_rate?;
    let channels = track.codec_params.channels.map(|c| c.count()).unwrap_or(2) as u32;
    let mut decoder =
        symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default()).ok()?;

    let mut meter = EbuR128::new(channels.max(1), sr, Mode::I | Mode::SAMPLE_PEAK).ok()?;
    let mut sample_buf: Option<SampleBuffer<f32>> = None;

    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymphoniaError::IoError(_)) => break,
            Err(_) => break,
        };
        if packet.track_id() != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(decoded) => {
                let spec = *decoded.spec();
                let frames = decoded.capacity() as u64;
                let buf = sample_buf.get_or_insert_with(|| SampleBuffer::<f32>::new(frames, spec));
                if buf.capacity() < decoded.frames() * spec.channels.count() {
                    *buf = SampleBuffer::<f32>::new(frames, spec);
                }
                buf.copy_interleaved_ref(decoded);
                let _ = meter.add_frames_f32(buf.samples());
            }
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(_) => break,
        }
    }

    finalize_ebur128_gain(&meter, channels)
}

fn finalize_ebur128_gain(meter: &EbuR128, channels: u32) -> Option<f32> {
    let loudness = meter.loudness_global().ok()?;
    if !loudness.is_finite() || loudness < -60.0 {
        return Some(1.0);
    }
    let mut peak = 0.0f64;
    for c in 0..channels {
        if let Ok(p) = meter.sample_peak(c) {
            peak = peak.max(p);
        }
    }
    let desired_db = (TARGET_LUFS - loudness).clamp(-14.0, 12.0);
    let mut linear = 10.0f64.powf(desired_db / 20.0);
    if peak > 1e-6 && linear * peak > MAX_TRUE_PEAK_LINEAR {
        linear = MAX_TRUE_PEAK_LINEAR / peak;
    }
    Some(linear.clamp(0.1, 4.0) as f32)
}
