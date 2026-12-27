use chrono::Local;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream};
use std::fs::{self, File};
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Native WAV audio recorder using `cpal` default input device (microphone or loopback).
pub struct AudioRecorder {
    recording: Arc<AtomicBool>,
    stream: Option<Stream>,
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

impl AudioRecorder {
    pub fn new(max_minutes: u64) -> Self {
        Self {
            recording: Arc::new(AtomicBool::new(false)),
            stream: None,
            output_path: None,
            started_at: None,
            writer: None,
            max_duration: Duration::from_secs(max_minutes.max(1) * 60),
        }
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

    pub fn start(&mut self, folder: Option<PathBuf>) -> Result<PathBuf, String> {
        if self.is_recording() {
            return Err("Already recording".into());
        }
        let host = cpal::default_host();
        let device = host
            .default_input_device()
            .ok_or_else(|| "No audio input device available".to_string())?;
        let config = device
            .default_input_config()
            .map_err(|e| format!("Input config error: {e}"))?;

        let dir = folder.unwrap_or_else(|| {
            directories::UserDirs::new()
                .map(|u| u.home_dir().join("Cassette recordings"))
                .unwrap_or_else(|| PathBuf::from("Cassette recordings"))
        });
        fs::create_dir_all(&dir).map_err(|e| format!("Cannot create folder: {e}"))?;
        let stamp = Local::now().format("%Y-%m-%d_%H-%M-%S");
        let path = dir.join(format!("Recording_{stamp}.wav"));

        let sr = config.sample_rate().0;
        let ch = config.channels();
        let fmt = config.sample_format();
        let sink = Arc::new(Mutex::new(
            WavSink::create(&path, sr, ch).map_err(|e| format!("Cannot create WAV: {e}"))?,
        ));
        let sink_cb = Arc::clone(&sink);
        let active_cb = Arc::clone(&self.recording);
        let err_fn = |err| tracing::error!("Recorder stream error: {err}");

        let stream_cfg: cpal::StreamConfig = config.into();
        let stream = match fmt {
            SampleFormat::F32 => device
                .build_input_stream(
                    &stream_cfg,
                    move |data: &[f32], _| {
                        if !active_cb.load(Ordering::Relaxed) {
                            return;
                        }
                        let pcm: Vec<i16> = data
                            .iter()
                            .map(|&s| (s.clamp(-1.0, 1.0) * 32767.0) as i16)
                            .collect();
                        if let Ok(mut w) = sink_cb.lock() {
                            w.write_i16(&pcm);
                        }
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| format!("Build input stream error: {e}"))?,
            SampleFormat::I16 => device
                .build_input_stream(
                    &stream_cfg,
                    move |data: &[i16], _| {
                        if !active_cb.load(Ordering::Relaxed) {
                            return;
                        }
                        if let Ok(mut w) = sink_cb.lock() {
                            w.write_i16(data);
                        }
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| format!("Build input stream error: {e}"))?,
            other => return Err(format!("Unsupported input format: {other:?}")),
        };

        self.recording.store(true, Ordering::Relaxed);
        stream
            .play()
            .map_err(|e| format!("Cannot start recording stream: {e}"))?;
        self.stream = Some(stream);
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
        self.stream = None;
        self.started_at = None;
        if let Some(sink) = self.writer.take() {
            if let Ok(mut w) = sink.lock() {
                let _ = w.finalize();
            }
        }
        self.output_path.take()
    }
}
