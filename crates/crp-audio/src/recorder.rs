use crate::ffmpeg::transcode_wav_to_flac;
use crate::meter::LevelMeter;
use chrono::Local;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, SupportedStreamConfig};
use crp_core::model::RecordSource;
use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::HeapRb;
use std::fs::{self, File};
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// Native audio recorder supporting System Audio loopback (`SYS`), Microphone (`MIC`),
/// or both mixed simultaneously (`S+M`). Feeds a live stereo [`LevelMeter`] during capture
/// and automatically transcodes finished takes to lossless FLAC when `ffmpeg` is available.
pub struct AudioRecorder {
    recording: Arc<AtomicBool>,
    meter: Arc<LevelMeter>,
    streams: Vec<Stream>,
    mixer_thread: Option<JoinHandle<()>>,
    output_path: Option<PathBuf>,
    started_at: Option<Instant>,
    writer: Option<Arc<Mutex<WavSink>>>,
    max_duration: Duration,
}

struct WavSink {
    writer: BufWriter<File>,
    sample_rate: u32,
    channels: u16,
    data_bytes: u32,
}

impl WavSink {
    fn create(path: &PathBuf, sample_rate: u32, channels: u16) -> std::io::Result<Self> {
        let file = File::create(path)?;
        let mut writer = BufWriter::new(file);
        writer.write_all(&[0u8; 44])?;
        Ok(Self {
            writer,
            sample_rate,
            channels,
            data_bytes: 0,
        })
    }

    fn write_i16(&mut self, samples: &[i16]) {
        for &s in samples {
            if self.writer.write_all(&s.to_le_bytes()).is_ok() {
                self.data_bytes = self.data_bytes.saturating_add(2);
            }
        }
    }

    fn finalize(&mut self) -> std::io::Result<()> {
        self.writer.flush()?;
        let byte_rate = self.sample_rate * self.channels as u32 * 2;
        let block_align = self.channels * 2;
        let riff_size = 36u32.saturating_add(self.data_bytes);

        let mut hdr = [0u8; 44];
        hdr[0..4].copy_from_slice(b"RIFF");
        hdr[4..8].copy_from_slice(&riff_size.to_le_bytes());
        hdr[8..12].copy_from_slice(b"WAVE");
        hdr[12..16].copy_from_slice(b"fmt ");
        hdr[16..20].copy_from_slice(&16u32.to_le_bytes());
        hdr[20..22].copy_from_slice(&1u16.to_le_bytes()); // PCM
        hdr[22..24].copy_from_slice(&self.channels.to_le_bytes());
        hdr[24..28].copy_from_slice(&self.sample_rate.to_le_bytes());
        hdr[28..32].copy_from_slice(&byte_rate.to_le_bytes());
        hdr[32..34].copy_from_slice(&block_align.to_le_bytes());
        hdr[34..36].copy_from_slice(&16u16.to_le_bytes());
        hdr[36..40].copy_from_slice(b"data");
        hdr[40..44].copy_from_slice(&self.data_bytes.to_le_bytes());

        self.writer.seek(SeekFrom::Start(0))?;
        self.writer.write_all(&hdr)?;
        self.writer.flush()
    }
}

/// Phase-continuous linear stereo resampler so asynchronous input streams with different
/// hardware sample rates (e.g. 44.1 kHz mic + 48 kHz WASAPI loopback) stay click-free and exact-speed.
pub(crate) struct StereoResampler {
    src_sr: u32,
    target_sr: u32,
    ratio: f64,
    pos: f64,
    prev_l: f32,
    prev_r: f32,
    has_prev: bool,
}

impl StereoResampler {
    pub(crate) fn new(src_sr: u32, target_sr: u32) -> Self {
        let s = src_sr.max(1);
        let t = target_sr.max(1);
        Self {
            src_sr: s,
            target_sr: t,
            ratio: s as f64 / t as f64,
            pos: 0.0,
            prev_l: 0.0,
            prev_r: 0.0,
            has_prev: false,
        }
    }

    pub(crate) fn process(&mut self, stereo_in: &[f32], out: &mut Vec<f32>) {
        out.clear();
        let in_frames = stereo_in.len() / 2;
        if in_frames == 0 {
            return;
        }
        if self.src_sr == self.target_sr {
            out.extend_from_slice(&stereo_in[..in_frames * 2]);
            return;
        }
        if !self.has_prev {
            self.prev_l = stereo_in[0];
            self.prev_r = stereo_in[1];
            self.has_prev = true;
        }

        let last_idx = (in_frames - 1) as f64;
        while self.pos <= last_idx {
            let (l, r) = if self.pos < 0.0 {
                let frac = (self.pos + 1.0) as f32;
                (
                    self.prev_l * (1.0 - frac) + stereo_in[0] * frac,
                    self.prev_r * (1.0 - frac) + stereo_in[1] * frac,
                )
            } else {
                let idx = self.pos.floor() as usize;
                let frac = (self.pos - idx as f64) as f32;
                let next = (idx + 1).min(in_frames - 1);
                (
                    stereo_in[2 * idx] * (1.0 - frac) + stereo_in[2 * next] * frac,
                    stereo_in[2 * idx + 1] * (1.0 - frac) + stereo_in[2 * next + 1] * frac,
                )
            };
            out.push(l);
            out.push(r);
            self.pos += self.ratio;
        }

        self.prev_l = stereo_in[2 * (in_frames - 1)];
        self.prev_r = stereo_in[2 * (in_frames - 1) + 1];
        self.pos -= in_frames as f64;
    }
}

/// Transparent unity-gain mix below ±0.85 with smooth soft-knee saturation above ±0.85
/// so loud system audio + microphone peaks blend cleanly without harsh digital clipping.
pub(crate) fn soft_clip(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.85 {
        x
    } else {
        let excess = (a - 0.85) / 0.15;
        x.signum() * (0.85 + 0.15 * excess.tanh())
    }
}

impl AudioRecorder {
    pub fn new(max_minutes: u64) -> Self {
        Self {
            recording: Arc::new(AtomicBool::new(false)),
            meter: Arc::new(LevelMeter::new()),
            streams: Vec::new(),
            mixer_thread: None,
            output_path: None,
            started_at: None,
            writer: None,
            max_duration: Duration::from_secs(max_minutes.max(1) * 60),
        }
    }

    pub fn meter(&self) -> &LevelMeter {
        &self.meter
    }

    pub fn is_recording(&self) -> bool {
        self.recording.load(Ordering::Relaxed)
    }

    pub fn elapsed_seconds(&self) -> f64 {
        self.started_at
            .map(|t| t.elapsed().as_secs_f64())
            .unwrap_or(0.0)
    }

    pub fn check_max_duration_exceeded(&self) -> bool {
        self.is_recording()
            && self
                .started_at
                .map(|t| t.elapsed() >= self.max_duration)
                .unwrap_or(false)
    }

    /// Starts recording from `source` (`System`, `Microphone`, or `SystemAndMic` mixed).
    pub fn start(&mut self, source: RecordSource, folder: Option<PathBuf>) -> Result<PathBuf, String> {
        if self.is_recording() {
            return Err("Already recording".into());
        }
        self.meter.reset();

        let dir = folder.unwrap_or_else(|| {
            directories::UserDirs::new()
                .map(|u| u.home_dir().join("Cassette recordings"))
                .unwrap_or_else(|| PathBuf::from("Cassette recordings"))
        });
        fs::create_dir_all(&dir).map_err(|e| format!("Cannot create folder: {e}"))?;
        let stamp = Local::now().format("%Y-%m-%d_%H-%M-%S");
        let path = dir.join(format!("Recording_{stamp}.wav"));

        let host = cpal::default_host();

        if source == RecordSource::SystemAndMic {
            let sys = select_system_loopback_device(&host);
            let mic = select_mic_device(&host);
            match (sys, mic) {
                (Ok((sys_dev, sys_cfg)), Ok((mic_dev, mic_cfg))) => {
                    return self.start_dual_mixed(sys_dev, sys_cfg, mic_dev, mic_cfg, path);
                }
                (Ok((dev, cfg)), Err(_)) | (Err(_), Ok((dev, cfg))) => {
                    return self.start_single(dev, cfg, path);
                }
                (Err(e), Err(_)) => return Err(e),
            }
        }

        let (device, config) = match source {
            RecordSource::Microphone => select_mic_device(&host)?,
            RecordSource::System | RecordSource::SystemAndMic => select_system_loopback_device(&host)?,
        };
        self.start_single(device, config, path)
    }

    fn start_single(
        &mut self,
        device: cpal::Device,
        config: SupportedStreamConfig,
        path: PathBuf,
    ) -> Result<PathBuf, String> {
        let sr = config.sample_rate().0;
        let ch = config.channels();
        let ch_usize = ch.max(1) as usize;
        let fmt = config.sample_format();
        let sink = Arc::new(Mutex::new(
            WavSink::create(&path, sr, ch).map_err(|e| format!("Cannot create WAV: {e}"))?,
        ));
        let sink_cb = Arc::clone(&sink);
        let active_cb = Arc::clone(&self.recording);
        let meter_cb = Arc::clone(&self.meter);
        let err_fn = |err| tracing::error!("Recorder stream error: {err}");

        let stream_cfg: cpal::StreamConfig = config.into();
        let stream = match fmt {
            SampleFormat::F32 => {
                let mut pcm = Vec::with_capacity(2048);
                device
                    .build_input_stream(
                        &stream_cfg,
                        move |data: &[f32], _| {
                            if !active_cb.load(Ordering::Relaxed) {
                                return;
                            }
                            meter_cb.feed_channels_f32(data, ch_usize);
                            pcm.clear();
                            pcm.extend(
                                data.iter()
                                    .map(|&s| (s.clamp(-1.0, 1.0) * 32767.0) as i16),
                            );
                            if let Ok(mut w) = sink_cb.lock() {
                                w.write_i16(&pcm);
                            }
                        },
                        err_fn,
                        None,
                    )
                    .map_err(|e| format!("Build capture stream error: {e}"))?
            }
            SampleFormat::I16 => device
                .build_input_stream(
                    &stream_cfg,
                    move |data: &[i16], _| {
                        if !active_cb.load(Ordering::Relaxed) {
                            return;
                        }
                        meter_cb.feed_channels_i16(data, ch_usize);
                        if let Ok(mut w) = sink_cb.lock() {
                            w.write_i16(data);
                        }
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| format!("Build capture stream error: {e}"))?,
            other => return Err(format!("Unsupported capture sample format: {other:?}")),
        };

        self.recording.store(true, Ordering::Relaxed);
        stream
            .play()
            .map_err(|e| format!("Cannot start recording stream: {e}"))?;
        self.streams = vec![stream];
        self.output_path = Some(path.clone());
        self.started_at = Some(Instant::now());
        self.writer = Some(sink);
        Ok(path)
    }

    fn start_dual_mixed(
        &mut self,
        sys_dev: cpal::Device,
        sys_cfg: SupportedStreamConfig,
        mic_dev: cpal::Device,
        mic_cfg: SupportedStreamConfig,
        path: PathBuf,
    ) -> Result<PathBuf, String> {
        let target_sr = sys_cfg.sample_rate().0.max(44_100);
        let sink = Arc::new(Mutex::new(
            WavSink::create(&path, target_sr, 2).map_err(|e| format!("Cannot create WAV: {e}"))?,
        ));

        // 2-second stereo ring buffer per source (interleaved L, R f32)
        let rb_cap = target_sr as usize * 4;
        let rb_sys = HeapRb::<f32>::new(rb_cap);
        let (sys_prod, mut sys_cons) = rb_sys.split();
        let rb_mic = HeapRb::<f32>::new(rb_cap);
        let (mic_prod, mut mic_cons) = rb_mic.split();

        let sys_stream = build_stereo_producer_stream(
            &sys_dev,
            sys_cfg,
            target_sr,
            sys_prod,
            Arc::clone(&self.recording),
        )?;
        let mic_stream = build_stereo_producer_stream(
            &mic_dev,
            mic_cfg,
            target_sr,
            mic_prod,
            Arc::clone(&self.recording),
        )?;

        self.recording.store(true, Ordering::Relaxed);
        sys_stream
            .play()
            .map_err(|e| format!("Cannot start loopback stream: {e}"))?;
        mic_stream
            .play()
            .map_err(|e| format!("Cannot start microphone stream: {e}"))?;

        let active_mix = Arc::clone(&self.recording);
        let sink_mix = Arc::clone(&sink);
        let meter_mix = Arc::clone(&self.meter);
        let handle = thread::Builder::new()
            .name("crp-rec-mixer".into())
            .spawn(move || {
                // Wall-clock paced real-time mixer:
                // - Emits exact `target_sr` stereo frames/sec (1.000x exact speed regardless of
                //   asynchronous WASAPI loopback vs microphone callback timing or silent loopback pauses).
                // - 35 ms pre-roll absorbs callback jitter so both streams stay continuously aligned.
                // - Drift clamp trims excess backlog > 160 ms down to ~40 ms on clock skew.
                const PREROLL_SECS: f64 = 0.035;
                let max_backlog_samples = ((target_sr as usize / 6) * 2).max(2048);
                let target_backlog_samples = ((target_sr as usize / 25) * 2).max(512);

                let start_time = Instant::now();
                let mut written_frames: u64 = 0;
                let mut mix_f32 = Vec::with_capacity(4096);
                let mut pcm = Vec::with_capacity(4096);

                while active_mix.load(Ordering::Relaxed) {
                    let due_secs = (start_time.elapsed().as_secs_f64() - PREROLL_SECS).max(0.0);
                    let due_frames = (due_secs * target_sr as f64) as u64;
                    let frames_to_write =
                        (due_frames.saturating_sub(written_frames) as usize).min(2048);

                    if frames_to_write < 128 {
                        thread::sleep(Duration::from_millis(4));
                        continue;
                    }

                    // Keep ring buffers bounded against startup bursts or hardware clock drift
                    for cons in [&mut sys_cons, &mut mic_cons] {
                        let occ = cons.occupied_len() & !1;
                        if occ > max_backlog_samples {
                            let drop_samples = (occ - target_backlog_samples) & !1;
                            for _ in 0..drop_samples {
                                let _ = cons.try_pop();
                            }
                        }
                    }

                    mix_f32.clear();
                    pcm.clear();
                    for _ in 0..frames_to_write {
                        let (sl, sr) = if sys_cons.occupied_len() >= 2 {
                            (
                                sys_cons.try_pop().unwrap_or(0.0),
                                sys_cons.try_pop().unwrap_or(0.0),
                            )
                        } else {
                            (0.0, 0.0)
                        };
                        let (ml, mr) = if mic_cons.occupied_len() >= 2 {
                            (
                                mic_cons.try_pop().unwrap_or(0.0),
                                mic_cons.try_pop().unwrap_or(0.0),
                            )
                        } else {
                            (0.0, 0.0)
                        };
                        let out_l = soft_clip(sl + ml);
                        let out_r = soft_clip(sr + mr);
                        mix_f32.push(out_l);
                        mix_f32.push(out_r);
                        pcm.push((out_l * 32767.0) as i16);
                        pcm.push((out_r * 32767.0) as i16);
                    }

                    meter_mix.feed_stereo_f32(&mix_f32);
                    if let Ok(mut w) = sink_mix.lock() {
                        w.write_i16(&pcm);
                    }
                    written_frames += frames_to_write as u64;
                }
            })
            .ok();

        self.streams = vec![sys_stream, mic_stream];
        self.mixer_thread = handle;
        self.output_path = Some(path.clone());
        self.started_at = Some(Instant::now());
        self.writer = Some(sink);
        Ok(path)
    }

    pub fn stop(&mut self) -> Option<PathBuf> {
        if !self.is_recording() {
            return None;
        }
        self.recording.store(false, Ordering::Relaxed);
        self.streams.clear();
        if let Some(h) = self.mixer_thread.take() {
            let _ = h.join();
        }
        self.meter.reset();
        self.started_at = None;
        if let Some(sink) = self.writer.take() {
            if let Ok(mut w) = sink.lock() {
                let _ = w.finalize();
            }
        }
        let wav_path = self.output_path.take()?;
        // Upgrade cleanly to lossless FLAC if ffmpeg is installed, otherwise keep lossless WAV
        Some(transcode_wav_to_flac(&wav_path).unwrap_or(wav_path))
    }
}

/// Captures from `device`, converts to stereo `f32`, resamples phase-continuously to `target_sr`
/// if needed, and pushes interleaved stereo samples into `prod`.
fn build_stereo_producer_stream(
    device: &cpal::Device,
    config: SupportedStreamConfig,
    target_sr: u32,
    mut prod: ringbuf::HeapProd<f32>,
    active: Arc<AtomicBool>,
) -> Result<Stream, String> {
    let src_sr = config.sample_rate().0.max(1);
    let ch = config.channels().max(1) as usize;
    let fmt = config.sample_format();
    let stream_cfg: cpal::StreamConfig = config.into();
    let err_fn = |err| tracing::error!("Recorder stream error: {err}");

    match fmt {
        SampleFormat::F32 => {
            let mut tmp = Vec::with_capacity(2048);
            let mut resampled = Vec::with_capacity(2048);
            let mut resampler = StereoResampler::new(src_sr, target_sr);
            device
                .build_input_stream(
                    &stream_cfg,
                    move |data: &[f32], _| {
                        if !active.load(Ordering::Relaxed) {
                            return;
                        }
                        tmp.clear();
                        for frame in data.chunks_exact(ch) {
                            let l = frame[0];
                            let r = if ch > 1 { frame[1] } else { l };
                            tmp.push(l);
                            tmp.push(r);
                        }
                        resampler.process(&tmp, &mut resampled);
                        let _ = prod.push_slice(&resampled);
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| format!("Build capture stream error: {e}"))
        }
        SampleFormat::I16 => {
            let mut tmp = Vec::with_capacity(2048);
            let mut resampled = Vec::with_capacity(2048);
            let mut resampler = StereoResampler::new(src_sr, target_sr);
            device
                .build_input_stream(
                    &stream_cfg,
                    move |data: &[i16], _| {
                        if !active.load(Ordering::Relaxed) {
                            return;
                        }
                        tmp.clear();
                        for frame in data.chunks_exact(ch) {
                            let l = frame[0] as f32 / 32768.0;
                            let r = if ch > 1 { frame[1] as f32 / 32768.0 } else { l };
                            tmp.push(l);
                            tmp.push(r);
                        }
                        resampler.process(&tmp, &mut resampled);
                        let _ = prod.push_slice(&resampled);
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| format!("Build capture stream error: {e}"))
        }
        other => Err(format!("Unsupported capture sample format: {other:?}")),
    }
}

fn select_mic_device(host: &cpal::Host) -> Result<(cpal::Device, SupportedStreamConfig), String> {
    let dev = host
        .default_input_device()
        .ok_or_else(|| "No microphone / audio input device available".to_string())?;
    let cfg = dev
        .default_input_config()
        .map_err(|e| format!("Microphone config error: {e}"))?;
    Ok((dev, cfg))
}

fn select_system_loopback_device(
    host: &cpal::Host,
) -> Result<(cpal::Device, SupportedStreamConfig), String> {
    // On Windows WASAPI, `cpal` supports native system loopback capture directly on the default output device!
    #[cfg(target_os = "windows")]
    {
        if let Some(out_dev) = host.default_output_device() {
            if let Ok(cfg) = out_dev.default_output_config() {
                return Ok((out_dev, cfg));
            }
        }
    }

    // On Linux / macOS: look for a monitor / loopback / stereo mix input device
    if let Ok(devs) = host.input_devices() {
        for dev in devs {
            if let Ok(name) = dev.name() {
                let low = name.to_ascii_lowercase();
                if low.contains("monitor") || low.contains("loopback") || low.contains("stereo mix") {
                    if let Ok(cfg) = dev.default_input_config() {
                        return Ok((dev, cfg));
                    }
                }
            }
        }
    }

    select_mic_device(host)
}
