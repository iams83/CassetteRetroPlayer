use crate::decoder::{BlankTapeGenerator, StreamDecoder};
use crate::mechanic::{MechanicBank, MechanicSound};
use crate::meter::LevelMeter;
use crate::tape_stage::TapeStage;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use crossbeam_channel::{Receiver, Sender, unbounded};
use crp_core::model::TapeType;
use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::HeapRb;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub enum AudioCommand {
    PlayTrack {
        path: PathBuf,
        /// Start offset of this clip inside `path` (`0.0` for normal un-spliced tracks).
        clip_start_seconds: f64,
        /// Maximum playable length of this clip on the tape (in seconds).
        clip_duration_seconds: f64,
        /// Playback start offset relative to `clip_start_seconds` (in seconds).
        start_seconds: f64,
        side_track_start_frame: u32,
        frame_seconds: f64,
        loudness_gain: f32,
    },
    PlayBlank {
        duration_seconds: f64,
        side_track_start_frame: u32,
        frame_seconds: f64,
    },
    Stop,
    SetPaused(bool),
    SetMasterGain(u8),
    SetLoudnessGain(f32),
    PlayMechanic(MechanicSound),
    SetWinding(bool),
    SetMechanicEnabled(bool),
    SetMechanicVolume(u8),
    SetTapeSound {
        enabled: bool,
        tape_type: TapeType,
        dolby_nr: bool,
    },
    Shutdown,
}

#[derive(Debug, Clone)]
pub enum AudioEvent {
    Progress { side_frame: u32 },
    TrackFinished,
    Error(String),
}

struct SharedAudioParams {
    master_gain: AtomicU32,
    loudness_gain: AtomicU32,
    mechanic_volume: AtomicU32,
    paused: AtomicBool,
    mechanic_enabled: AtomicBool,
    winding: AtomicBool,
    flush_ring: AtomicBool,
    tape_enabled: AtomicBool,
    tape_type: AtomicU8,
    dolby_nr: AtomicBool,
}

impl SharedAudioParams {
    fn new(
        master_vol: u8,
        mechanic_vol: u8,
        mechanic_enabled: bool,
        tape_enabled: bool,
        tape_type: TapeType,
        dolby_nr: bool,
    ) -> Self {
        Self {
            master_gain: AtomicU32::new(vol_to_linear(master_vol).to_bits()),
            loudness_gain: AtomicU32::new(1.0f32.to_bits()),
            mechanic_volume: AtomicU32::new((mechanic_vol.min(100) as f32 / 100.0).to_bits()),
            paused: AtomicBool::new(false),
            mechanic_enabled: AtomicBool::new(mechanic_enabled),
            winding: AtomicBool::new(false),
            flush_ring: AtomicBool::new(false),
            tape_enabled: AtomicBool::new(tape_enabled),
            tape_type: AtomicU8::new(tape_type.to_u8()),
            dolby_nr: AtomicBool::new(dolby_nr),
        }
    }
}

fn vol_to_linear(pct: u8) -> f32 {
    let x = pct.min(100) as f32 / 100.0;
    // Perceptually natural volume curve (quadratic with soft floor)
    x * x
}

struct ActiveOneShot {
    sound: MechanicSound,
    cursor: usize,
}

/// Real-time audio engine with lock-free SPSC ring buffer between decoder and `cpal` callback.
pub struct AudioEngine {
    cmd_tx: Sender<AudioCommand>,
    event_rx: Receiver<AudioEvent>,
    meter: Arc<LevelMeter>,
    params: Arc<SharedAudioParams>,
    mech_tx: Sender<MechanicSound>,
    _stream: Option<Stream>,
    output_available: bool,
}

impl AudioEngine {
    pub fn start(
        silent: bool,
        master_volume: u8,
        mechanic_volume: u8,
        mechanic_enabled: bool,
        tape_enabled: bool,
        tape_type: TapeType,
        dolby_nr: bool,
    ) -> Self {
        let meter = Arc::new(LevelMeter::new());
        let params = Arc::new(SharedAudioParams::new(
            master_volume,
            mechanic_volume,
            mechanic_enabled,
            tape_enabled,
            tape_type,
            dolby_nr,
        ));
        let (cmd_tx, cmd_rx) = unbounded::<AudioCommand>();
        let (event_tx, event_rx) = unbounded::<AudioEvent>();
        let (mech_tx, mech_rx) = unbounded::<MechanicSound>();

        // ~0.75 s stereo buffer at 48 kHz = 72_000 f32 samples
        let rb = HeapRb::<f32>::new(96_000);
        let (mut prod, cons) = rb.split();

        let (stream, sample_rate, output_available) = if silent {
            (None, 44_100u32, false)
        } else {
            match open_output_stream(
                cons,
                Arc::clone(&meter),
                Arc::clone(&params),
                mech_rx,
            ) {
                Ok((s, sr)) => (Some(s), sr, true),
                Err(err) => {
                    tracing::warn!("Audio output unavailable ({err}); running in silent mode");
                    (None, 44_100u32, false)
                }
            }
        };

        let params_dec = Arc::clone(&params);
        let meter_dec = Arc::clone(&meter);
        let _ = thread::Builder::new()
            .name("crp-audio-decoder".into())
            .spawn(move || {
                decoder_thread(
                    cmd_rx,
                    event_tx,
                    &mut prod,
                    sample_rate,
                    output_available,
                    params_dec,
                    meter_dec,
                );
            });

        Self {
            cmd_tx,
            event_rx,
            meter,
            params,
            mech_tx,
            _stream: stream,
            output_available,
        }
    }

    pub fn is_output_available(&self) -> bool {
        self.output_available
    }

    pub fn meter(&self) -> &Arc<LevelMeter> {
        &self.meter
    }

    pub fn send(&self, cmd: AudioCommand) {
        match &cmd {
            AudioCommand::SetPaused(p) => {
                self.params.paused.store(*p, Ordering::Relaxed);
                if *p {
                    self.meter.reset();
                }
            }
            AudioCommand::SetMasterGain(pct) => {
                self.params
                    .master_gain
                    .store(vol_to_linear(*pct).to_bits(), Ordering::Relaxed);
            }
            AudioCommand::SetLoudnessGain(g) => {
                self.params
                    .loudness_gain
                    .store(g.clamp(0.1, 4.0).to_bits(), Ordering::Relaxed);
            }
            AudioCommand::SetMechanicEnabled(e) => {
                self.params.mechanic_enabled.store(*e, Ordering::Relaxed);
                if !e {
                    self.params.winding.store(false, Ordering::Relaxed);
                }
            }
            AudioCommand::SetMechanicVolume(v) => {
                self.params
                    .mechanic_volume
                    .store(((*v).min(100) as f32 / 100.0).to_bits(), Ordering::Relaxed);
            }
            AudioCommand::SetWinding(w) => {
                let active = *w && self.params.mechanic_enabled.load(Ordering::Relaxed);
                self.params.winding.store(active, Ordering::Relaxed);
            }
            AudioCommand::SetTapeSound {
                enabled,
                tape_type,
                dolby_nr,
            } => {
                self.params.tape_type.store(tape_type.to_u8(), Ordering::Relaxed);
                self.params.dolby_nr.store(*dolby_nr, Ordering::Relaxed);
                self.params.tape_enabled.store(*enabled, Ordering::Relaxed);
                return;
            }
            AudioCommand::PlayMechanic(s) => {
                if *s == MechanicSound::Reject
                    || (self.params.mechanic_enabled.load(Ordering::Relaxed)
                        && *s != MechanicSound::Wind)
                {
                    let _ = self.mech_tx.send(*s);
                }
                return;
            }
            _ => {}
        }
        let _ = self.cmd_tx.send(cmd);
    }

    pub fn drain_events(&self) -> Vec<AudioEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = self.event_rx.try_recv() {
            out.push(ev);
        }
        out
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(AudioCommand::Shutdown);
    }
}

fn open_output_stream(
    mut cons: ringbuf::HeapCons<f32>,
    meter: Arc<LevelMeter>,
    params: Arc<SharedAudioParams>,
    mech_rx: Receiver<MechanicSound>,
) -> Result<(Stream, u32), String> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| "No default audio output device".to_string())?;
    let supported = device
        .default_output_config()
        .map_err(|e| format!("Default output config error: {e}"))?;
    let sample_rate = supported.sample_rate().0;
    let channels = supported.channels() as usize;
    let sample_format = supported.sample_format();
    let config: StreamConfig = supported.into();

    let bank = MechanicBank::render_for_rate(sample_rate);
    let mut tape_stage = TapeStage::new(
        sample_rate,
        params.tape_enabled.load(Ordering::Relaxed),
        TapeType::from_u8(params.tape_type.load(Ordering::Relaxed)),
        params.dolby_nr.load(Ordering::Relaxed),
    );
    let mut active_oneshots: Vec<ActiveOneShot> = Vec::with_capacity(8);
    let mut wind_cursor = 0usize;
    let mut smoothed_gain = f32::from_bits(params.master_gain.load(Ordering::Relaxed));
    let mut meter_scratch: Vec<f32> = Vec::with_capacity(4096);

    let err_fn = |err| tracing::error!("cpal output stream error: {err}");

    let mut fill_stereo = move |out_stereo: &mut Vec<f32>, frames: usize| {
        out_stereo.clear();
        out_stereo.resize(frames * 2, 0.0);

        if params.flush_ring.swap(false, Ordering::AcqRel) {
            cons.skip(cons.occupied_len());
        }

        while let Ok(sound) = mech_rx.try_recv() {
            if active_oneshots.len() < 12 {
                active_oneshots.push(ActiveOneShot { sound, cursor: 0 });
            }
        }

        let paused = params.paused.load(Ordering::Relaxed);
        let target_master = f32::from_bits(params.master_gain.load(Ordering::Relaxed));
        let loudness = f32::from_bits(params.loudness_gain.load(Ordering::Relaxed));
        let mech_enabled = params.mechanic_enabled.load(Ordering::Relaxed);
        let mech_vol = f32::from_bits(params.mechanic_volume.load(Ordering::Relaxed));
        let winding = params.winding.load(Ordering::Relaxed) && mech_enabled;
        let tape_enabled = params.tape_enabled.load(Ordering::Relaxed);
        let tape_type = TapeType::from_u8(params.tape_type.load(Ordering::Relaxed));
        let dolby_nr = params.dolby_nr.load(Ordering::Relaxed);

        let mut had_music = false;
        meter_scratch.clear();

        for f in 0..frames {
            smoothed_gain += (target_master - smoothed_gain) * 0.004;

            let (mut l, mut r) = if !paused && cons.occupied_len() >= 2 {
                let sl = cons.try_pop().unwrap_or(0.0);
                let sr = cons.try_pop().unwrap_or(0.0);
                had_music = true;
                (sl * loudness, sr * loudness)
            } else {
                (0.0, 0.0)
            };

            if had_music {
                tape_stage.process_frame(&mut l, &mut r, tape_enabled, tape_type, dolby_nr);
                meter_scratch.push(l);
                meter_scratch.push(r);
            }

            l *= smoothed_gain;
            r *= smoothed_gain;

            let mut m_sample = 0.0f32;
            let mut r_sample = 0.0f32;
            let mut i = 0;
            while i < active_oneshots.len() {
                let snd = active_oneshots[i].sound;
                let clip = bank.clip(snd);
                let c = active_oneshots[i].cursor;
                if c < clip.len() {
                    if snd == MechanicSound::Reject {
                        r_sample += clip[c];
                    } else if mech_enabled {
                        m_sample += clip[c];
                    }
                    active_oneshots[i].cursor += 1;
                    i += 1;
                } else {
                    active_oneshots.swap_remove(i);
                }
            }
            if mech_enabled && winding {
                let wclip = bank.clip(MechanicSound::Wind);
                if !wclip.is_empty() {
                    m_sample += wclip[wind_cursor % wclip.len()];
                    wind_cursor = (wind_cursor + 1) % wclip.len();
                }
            }
            if m_sample != 0.0 {
                let scaled_m = m_sample * mech_vol * smoothed_gain.max(0.25);
                l += scaled_m;
                r += scaled_m;
            }
            if r_sample != 0.0 {
                // Reject "meeec" alert always stays clearly audible
                let scaled_r = r_sample * mech_vol.max(0.45) * smoothed_gain.max(0.35);
                l += scaled_r;
                r += scaled_r;
            }

            out_stereo[2 * f] = l.clamp(-1.0, 1.0);
            out_stereo[2 * f + 1] = r.clamp(-1.0, 1.0);
        }

        if had_music && !meter_scratch.is_empty() {
            meter.feed_stereo_f32(&meter_scratch);
        }
    };

    let mut stereo_buf: Vec<f32> = Vec::with_capacity(4096);

    let stream = match sample_format {
        SampleFormat::F32 => device
            .build_output_stream(
                &config,
                move |data: &mut [f32], _| {
                    let frames = data.len() / channels.max(1);
                    fill_stereo(&mut stereo_buf, frames);
                    for f in 0..frames {
                        let l = stereo_buf[2 * f];
                        let r = stereo_buf[2 * f + 1];
                        for c in 0..channels {
                            data[f * channels + c] = if c == 0 {
                                l
                            } else if c == 1 {
                                r
                            } else {
                                (l + r) * 0.5
                            };
                        }
                    }
                },
                err_fn,
                None,
            )
            .map_err(|e| format!("Build f32 stream error: {e}"))?,
        SampleFormat::I16 => device
            .build_output_stream(
                &config,
                move |data: &mut [i16], _| {
                    let frames = data.len() / channels.max(1);
                    fill_stereo(&mut stereo_buf, frames);
                    for f in 0..frames {
                        let l = (stereo_buf[2 * f] * 32767.0) as i16;
                        let r = (stereo_buf[2 * f + 1] * 32767.0) as i16;
                        for c in 0..channels {
                            data[f * channels + c] = if c == 0 { l } else { r };
                        }
                    }
                },
                err_fn,
                None,
            )
            .map_err(|e| format!("Build i16 stream error: {e}"))?,
        SampleFormat::U16 => device
            .build_output_stream(
                &config,
                move |data: &mut [u16], _| {
                    let frames = data.len() / channels.max(1);
                    fill_stereo(&mut stereo_buf, frames);
                    for f in 0..frames {
                        let l = ((stereo_buf[2 * f] * 0.5 + 0.5) * 65535.0) as u16;
                        let r = ((stereo_buf[2 * f + 1] * 0.5 + 0.5) * 65535.0) as u16;
                        for c in 0..channels {
                            data[f * channels + c] = if c == 0 { l } else { r };
                        }
                    }
                },
                err_fn,
                None,
            )
            .map_err(|e| format!("Build u16 stream error: {e}"))?,
        other => return Err(format!("Unsupported output sample format: {other:?}")),
    };

    stream
        .play()
        .map_err(|e| format!("Failed to start audio stream: {e}"))?;
    Ok((stream, sample_rate))
}

enum ActiveSource {
    File {
        decoder: StreamDecoder,
        clip_start_seconds: f64,
        max_file_seconds: f64,
        side_track_start_frame: u32,
        frame_seconds: f64,
    },
    Blank {
        generator: BlankTapeGenerator,
        side_track_start_frame: u32,
        frame_seconds: f64,
        start_offset_secs: f64,
    },
}

fn decoder_thread(
    cmd_rx: Receiver<AudioCommand>,
    event_tx: Sender<AudioEvent>,
    prod: &mut ringbuf::HeapProd<f32>,
    target_rate: u32,
    output_available: bool,
    params: Arc<SharedAudioParams>,
    meter: Arc<LevelMeter>,
) {
    let mut source: Option<ActiveSource> = None;
    let mut pending_samples: Vec<f32> = Vec::with_capacity(8192);
    let mut pending_cursor: usize = 0;
    let mut last_report = Instant::now();
    let mut finished_waiting_drain = false;

    loop {
        // Handle all incoming commands immediately.
        let recv_result = if source.is_none() && !finished_waiting_drain {
            cmd_rx.recv().ok()
        } else {
            cmd_rx.try_recv().ok()
        };

        if let Some(cmd) = recv_result {
            match cmd {
                AudioCommand::Shutdown => break,
                AudioCommand::Stop => {
                    source = None;
                    pending_samples.clear();
                    pending_cursor = 0;
                    finished_waiting_drain = false;
                    params.paused.store(false, Ordering::Relaxed);
                    params.flush_ring.store(true, Ordering::Release);
                    meter.reset();
                    continue;
                }
                AudioCommand::PlayTrack {
                    path,
                    clip_start_seconds,
                    clip_duration_seconds,
                    start_seconds,
                    side_track_start_frame,
                    frame_seconds,
                    loudness_gain,
                } => {
                    pending_samples.clear();
                    pending_cursor = 0;
                    finished_waiting_drain = false;
                    params.paused.store(false, Ordering::Relaxed);
                    params
                        .loudness_gain
                        .store(loudness_gain.clamp(0.1, 4.0).to_bits(), Ordering::Relaxed);
                    params.flush_ring.store(true, Ordering::Release);
                    let file_start = (clip_start_seconds + start_seconds).max(0.0);
                    let max_file_seconds = if clip_duration_seconds > 0.0 {
                        clip_start_seconds + clip_duration_seconds
                    } else {
                        f64::INFINITY
                    };
                    match StreamDecoder::open(&path, file_start, target_rate) {
                        Ok(dec) => {
                            source = Some(ActiveSource::File {
                                decoder: dec,
                                clip_start_seconds: clip_start_seconds.max(0.0),
                                max_file_seconds,
                                side_track_start_frame,
                                frame_seconds: frame_seconds.max(0.001),
                            });
                        }
                        Err(err) => {
                            source = None;
                            let _ = event_tx.send(AudioEvent::Error(err));
                            let _ = event_tx.send(AudioEvent::TrackFinished);
                        }
                    }
                    continue;
                }
                AudioCommand::PlayBlank {
                    duration_seconds,
                    side_track_start_frame,
                    frame_seconds,
                } => {
                    pending_samples.clear();
                    pending_cursor = 0;
                    finished_waiting_drain = false;
                    params
                        .loudness_gain
                        .store(1.0f32.to_bits(), Ordering::Relaxed);
                    params.flush_ring.store(true, Ordering::Release);
                    source = Some(ActiveSource::Blank {
                        generator: BlankTapeGenerator::new(duration_seconds, target_rate),
                        side_track_start_frame,
                        frame_seconds: frame_seconds.max(0.001),
                        start_offset_secs: 0.0,
                    });
                    continue;
                }
                _ => continue,
            }
        }

        if params.paused.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(12));
            continue;
        }

        if finished_waiting_drain {
            if !output_available || prod.occupied_len() < 1024 {
                finished_waiting_drain = false;
                let _ = event_tx.send(AudioEvent::TrackFinished);
            } else {
                thread::sleep(Duration::from_millis(8));
            }
            continue;
        }

        // Push any buffered samples into the lock-free ring buffer.
        if pending_cursor < pending_samples.len() {
            if !output_available {
                // Silent pacing for headless mode
                thread::sleep(Duration::from_millis(20));
            } else {
                let pushed = prod.push_slice(&pending_samples[pending_cursor..]);
                pending_cursor += pushed;
                if pending_cursor < pending_samples.len() {
                    thread::sleep(Duration::from_millis(6));
                    continue;
                }
            }
        }

        pending_samples.clear();
        pending_cursor = 0;

        if let Some(active) = source.as_mut() {
            let more = match active {
                ActiveSource::File {
                    decoder,
                    clip_start_seconds,
                    max_file_seconds,
                    side_track_start_frame,
                    frame_seconds,
                } => {
                    let prev_pos = decoder.position_seconds();
                    let res = decoder.next_stereo_chunk(&mut pending_samples);
                    let cur_pos = decoder.position_seconds();

                    let mut reached_clip_end = false;
                    if cur_pos >= *max_file_seconds {
                        reached_clip_end = true;
                        let overshoot_secs = (cur_pos - *max_file_seconds).max(0.0);
                        let overshoot_frames =
                            (overshoot_secs * target_rate.max(1) as f64).round() as usize;
                        let trim_samples = (overshoot_frames * 2).min(pending_samples.len());
                        let keep = pending_samples.len().saturating_sub(trim_samples) & !1;
                        pending_samples.truncate(keep);
                    } else if prev_pos >= *max_file_seconds {
                        reached_clip_end = true;
                        pending_samples.clear();
                    }

                    if last_report.elapsed() >= Duration::from_millis(35) {
                        let buffered_secs =
                            (prod.occupied_len() as f64) / (2.0 * target_rate.max(1) as f64);
                        let local_secs =
                            (cur_pos.min(*max_file_seconds) - *clip_start_seconds - buffered_secs)
                                .max(0.0);
                        let local_frame = (local_secs / *frame_seconds).floor() as u32;
                        let _ = event_tx.send(AudioEvent::Progress {
                            side_frame: side_track_start_frame.saturating_add(local_frame),
                        });
                        last_report = Instant::now();
                    }
                    match res {
                        Ok(has_more) => has_more && !reached_clip_end,
                        Err(err) => {
                            let _ = event_tx.send(AudioEvent::Error(err));
                            false
                        }
                    }
                }
                ActiveSource::Blank {
                    generator,
                    side_track_start_frame,
                    frame_seconds,
                    start_offset_secs,
                } => {
                    let has_more = generator.next_chunk(1024, &mut pending_samples);
                    if last_report.elapsed() >= Duration::from_millis(35) {
                        let buffered_secs =
                            (prod.occupied_len() as f64) / (2.0 * target_rate.max(1) as f64);
                        let pos_secs = (*start_offset_secs + generator.position_seconds()
                            - buffered_secs)
                            .max(0.0);
                        let local_frame = (pos_secs / *frame_seconds).floor() as u32;
                        let _ = event_tx.send(AudioEvent::Progress {
                            side_frame: side_track_start_frame.saturating_add(local_frame),
                        });
                        last_report = Instant::now();
                    }
                    has_more
                }
            };

            if !more {
                source = None;
                finished_waiting_drain = true;
            }
        }
    }
}
