use crate::ffmpeg::FfmpegPipeDecoder;
use std::fs::File;
use std::path::Path;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{Decoder, DecoderOptions};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::Time;

/// Unified streaming audio decoder: native `Symphonia` first (zero subprocesses),
/// with seamless fallback to `ffmpeg` pipe for Opus, WMA, APE, WavPack, MPC, HE-AAC, etc.
pub enum StreamDecoder {
    Native(Box<NativeSymphoniaDecoder>),
    Ffmpeg(Box<FfmpegPipeDecoder>),
}

impl StreamDecoder {
    pub fn open(path: &Path, start_seconds: f64, target_rate: u32) -> Result<Self, String> {
        match NativeSymphoniaDecoder::open(path, start_seconds, target_rate) {
            Ok(native) => Ok(Self::Native(Box::new(native))),
            Err(native_err) => {
                match FfmpegPipeDecoder::open(path, start_seconds, target_rate) {
                    Ok(ff) => {
                        tracing::info!("Decoding {} via ffmpeg fallback", path.display());
                        Ok(Self::Ffmpeg(Box::new(ff)))
                    }
                    Err(ff_err) => Err(format!("{native_err} ({ff_err})")),
                }
            }
        }
    }

    pub fn position_seconds(&self) -> f64 {
        match self {
            Self::Native(n) => n.position_seconds(),
            Self::Ffmpeg(f) => f.position_seconds(),
        }
    }

    pub fn next_stereo_chunk(&mut self, out: &mut Vec<f32>) -> Result<bool, String> {
        match self {
            Self::Native(n) => n.next_stereo_chunk(out),
            Self::Ffmpeg(f) => f.next_stereo_chunk(out),
        }
    }
}

pub struct NativeSymphoniaDecoder {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track_id: u32,
    src_rate: u32,
    target_rate: u32,
    src_channels: usize,
    sample_buf: Option<SampleBuffer<f32>>,
    resample_pos: f64,
    prev_l: f32,
    prev_r: f32,
    pub decoded_src_samples: u64,
}

impl NativeSymphoniaDecoder {
    pub fn open(path: &Path, start_seconds: f64, target_rate: u32) -> Result<Self, String> {
        let file = File::open(path).map_err(|e| format!("Cannot open {}: {e}", path.display()))?;
        let mss = MediaSourceStream::new(Box::new(file), Default::default());
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }
        let probed = symphonia::default::get_probe()
            .format(
                &hint,
                mss,
                &FormatOptions {
                    enable_gapless: true,
                    ..Default::default()
                },
                &MetadataOptions::default(),
            )
            .map_err(|e| format!("Unsupported format {}: {e}", path.display()))?;

        let mut format = probed.format;
        let track = format
            .default_track()
            .ok_or_else(|| format!("No audio track in {}", path.display()))?;
        let track_id = track.id;
        let src_rate = track.codec_params.sample_rate.unwrap_or(44_100);
        let src_channels = track
            .codec_params
            .channels
            .map(|c| c.count())
            .unwrap_or(2)
            .max(1);

        let mut decoder = symphonia::default::get_codecs()
            .make(&track.codec_params, &DecoderOptions::default())
            .map_err(|e| format!("No native codec for {}: {e}", path.display()))?;

        let mut decoded_src_samples = 0u64;
        if start_seconds > 0.05 {
            let secs = start_seconds.floor() as u64;
            let frac = start_seconds - secs as f64;
            let seek_res = format.seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time: Time::new(secs, frac),
                    track_id: Some(track_id),
                },
            );
            if seek_res.is_ok() {
                decoder.reset();
                decoded_src_samples = (start_seconds * src_rate as f64).round() as u64;
            }
        }

        Ok(Self {
            format,
            decoder,
            track_id,
            src_rate,
            target_rate,
            src_channels,
            sample_buf: None,
            resample_pos: 0.0,
            prev_l: 0.0,
            prev_r: 0.0,
            decoded_src_samples,
        })
    }

    pub fn position_seconds(&self) -> f64 {
        self.decoded_src_samples as f64 / self.src_rate.max(1) as f64
    }

    pub fn next_stereo_chunk(&mut self, out: &mut Vec<f32>) -> Result<bool, String> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(p) => p,
                Err(SymphoniaError::IoError(e))
                    if e.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    return Ok(false);
                }
                Err(SymphoniaError::ResetRequired) => {
                    self.decoder.reset();
                    continue;
                }
                Err(_) => return Ok(false),
            };
            if packet.track_id() != self.track_id {
                continue;
            }
            match self.decoder.decode(&packet) {
                Ok(decoded) => {
                    let spec = *decoded.spec();
                    let frames = decoded.frames();
                    if frames == 0 {
                        continue;
                    }
                    self.src_channels = spec.channels.count().max(1);
                    let cap = decoded.capacity() as u64;
                    let buf = self
                        .sample_buf
                        .get_or_insert_with(|| SampleBuffer::<f32>::new(cap, spec));
                    if buf.capacity() < frames * self.src_channels {
                        *buf = SampleBuffer::<f32>::new(cap, spec);
                    }
                    buf.copy_interleaved_ref(decoded);
                    let samples = buf.samples();
                    let ch = self.src_channels;
                    self.decoded_src_samples =
                        self.decoded_src_samples.saturating_add(frames as u64);

                    if self.src_rate == self.target_rate {
                        out.reserve(frames * 2);
                        for frame in samples.chunks_exact(ch) {
                            let l = frame[0];
                            let r = if ch > 1 { frame[1] } else { l };
                            out.push(l);
                            out.push(r);
                        }
                    } else {
                        let step = self.src_rate as f64 / self.target_rate as f64;
                        let mut pos = self.resample_pos;
                        let f_len = frames as f64;
                        while pos < f_len {
                            let idx = pos.floor() as isize;
                            let frac = (pos - idx as f64) as f32;
                            let (l0, r0) = if idx < 0 {
                                (self.prev_l, self.prev_r)
                            } else {
                                let i = (idx as usize).min(frames - 1) * ch;
                                let l = samples[i];
                                let r = if ch > 1 { samples[i + 1] } else { l };
                                (l, r)
                            };
                            let i1 = ((idx + 1).max(0) as usize).min(frames - 1) * ch;
                            let l1 = samples[i1];
                            let r1 = if ch > 1 { samples[i1 + 1] } else { l1 };
                            out.push(l0 + (l1 - l0) * frac);
                            out.push(r0 + (r1 - r0) * frac);
                            pos += step;
                        }
                        self.resample_pos = pos - f_len;
                        let last = (frames - 1) * ch;
                        self.prev_l = samples[last];
                        self.prev_r = if ch > 1 { samples[last + 1] } else { self.prev_l };
                    }
                    return Ok(true);
                }
                Err(SymphoniaError::DecodeError(_)) => continue,
                Err(_) => return Ok(false),
            }
        }
    }
}

/// Subtle warm analog tape hiss generator for blank tape segments (zero allocations).
pub struct BlankTapeGenerator {
    state: u64,
    lp_l: f32,
    lp_r: f32,
    remaining_samples: u64,
    played_samples: u64,
    sample_rate: u32,
}

impl BlankTapeGenerator {
    pub fn new(duration_seconds: f64, sample_rate: u32) -> Self {
        let total = (duration_seconds.max(0.0) * sample_rate as f64).round() as u64;
        Self {
            state: 0x517C_C1B7_2722_0A95,
            lp_l: 0.0,
            lp_r: 0.0,
            remaining_samples: total,
            played_samples: 0,
            sample_rate,
        }
    }

    fn next_white(&mut self) -> f32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        ((x >> 40) as f32 / ((1u32 << 24) as f32)) * 2.0 - 1.0
    }

    pub fn position_seconds(&self) -> f64 {
        self.played_samples as f64 / self.sample_rate.max(1) as f64
    }

    pub fn next_chunk(&mut self, frames: usize, out: &mut Vec<f32>) -> bool {
        if self.remaining_samples == 0 {
            return false;
        }
        let n = (frames as u64).min(self.remaining_samples) as usize;
        out.reserve(n * 2);
        for _ in 0..n {
            let wl = self.next_white();
            let wr = self.next_white();
            self.lp_l += 0.06 * (wl - self.lp_l);
            self.lp_r += 0.06 * (wr - self.lp_r);
            // Warm analog blank-tape floor: gentle brown body + subtle air hiss
            out.push(self.lp_l * 0.018 + wl * 0.0022);
            out.push(self.lp_r * 0.018 + wr * 0.0022);
        }
        self.remaining_samples -= n as u64;
        self.played_samples += n as u64;
        self.remaining_samples > 0
    }
}
