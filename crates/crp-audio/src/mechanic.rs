use std::f64::consts::PI;

pub const SYNTH_RATE: u32 = 44_100;

/// Embedded button click WAV from the original project.
static BUTTON_CLICK_WAV: &[u8] = include_bytes!("../../../assets/audio/button14.wav");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MechanicSound {
    Insert,
    Eject,
    AutoStop,
    Reverse,
    Wind,
    KeyClick,
    Reject,
}

impl MechanicSound {
    pub const ALL: [Self; 7] = [
        Self::Insert,
        Self::Eject,
        Self::AutoStop,
        Self::Reverse,
        Self::Wind,
        Self::KeyClick,
        Self::Reject,
    ];

    pub fn index(self) -> usize {
        self as usize
    }
}

/// Deterministic XorShift64 + Box-Muller Gaussian PRNG so synthesized noises match across runs.
struct GaussianRng {
    state: u64,
    spare: Option<f64>,
}

impl GaussianRng {
    fn new(seed: u64) -> Self {
        Self {
            state: seed.wrapping_add(0x9E37_79B9_7F4A_7C15),
            spare: None,
        }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    fn next_f64_01(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64 + 0.5) / ((1u64 << 53) as f64)
    }

    fn next_gaussian(&mut self) -> f64 {
        if let Some(s) = self.spare.take() {
            return s;
        }
        let u1 = self.next_f64_01().max(1e-12);
        let u2 = self.next_f64_01();
        let mag = (-2.0 * u1.ln()).sqrt();
        let angle = 2.0 * PI * u2;
        self.spare = Some(mag * angle.sin());
        mag * angle.cos()
    }
}

fn thump(rng: &mut GaussianRng, start: f64, length: f64, freq: f64, level: f64) -> Vec<f64> {
    let rate = SYNTH_RATE as f64;
    let total = ((start + length + 0.12) * rate) as usize;
    let first = (start * rate) as usize;
    let mut samples = vec![0.0; total];
    let mut lowpass = 0.0;
    for (i, sample) in samples.iter_mut().enumerate().skip(first) {
        let t = (i - first) as f64 / rate;
        let tone = (2.0 * PI * freq * t * (1.0 - 0.9 * t)).sin() * (-t / (length * 0.45)).exp();
        lowpass += 0.25 * (rng.next_gaussian() - lowpass);
        let click = lowpass * (-t / 0.006).exp();
        *sample = level * (0.8 * tone + 0.6 * click);
    }
    samples
}

fn clunk(rng: &mut GaussianRng, start: f64, decay: f64, level: f64) -> Vec<f64> {
    let rate = SYNTH_RATE as f64;
    let total = ((start + 6.0 * decay + 0.01) * rate) as usize;
    let first = (start * rate) as usize;
    let mut samples = vec![0.0; total];
    let mut lp1 = 0.0;
    let mut lp2 = 0.0;
    for (i, sample) in samples.iter_mut().enumerate().skip(first) {
        let t = (i - first) as f64 / rate;
        lp1 += 0.10 * (rng.next_gaussian() - lp1);
        lp2 += 0.10 * (lp1 - lp2);
        *sample = level * 3.2 * lp2 * (t / 0.002).min(1.0) * (-t / decay).exp();
    }
    samples
}

fn rattle(rng: &mut GaussianRng, start: f64, length: f64) -> Vec<f64> {
    let rate = SYNTH_RATE as f64;
    let total = ((start + length) * rate) as usize;
    let first = (start * rate) as usize;
    let mut samples = vec![0.0; total];
    let mut lp = 0.0;
    for (i, sample) in samples.iter_mut().enumerate().skip(first) {
        let t = (i - first) as f64 / rate;
        lp += 0.12 * (rng.next_gaussian() - lp);
        *sample =
            0.5 * lp * (-t / (length * 0.3)).exp() * (0.6 + 0.4 * (2.0 * PI * 38.0 * t).sin());
    }
    samples
}

fn wind(rng: &mut GaussianRng) -> Vec<f64> {
    let length = SYNTH_RATE as usize;
    let overlap = length / 10;
    let mut noise = vec![0.0; length + overlap];
    let mut lp1 = 0.0;
    let mut lp2 = 0.0;
    for n in &mut noise {
        lp1 += 0.08 * (rng.next_gaussian() - lp1);
        lp2 += 0.30 * (lp1 - lp2);
        *n = lp2;
    }

    let rate = SYNTH_RATE as f64;
    let mut samples = vec![0.0; length];
    for (i, sample) in samples.iter_mut().enumerate() {
        let t = i as f64 / rate;
        let mut n = noise[i];
        if i < overlap {
            let fade = i as f64 / overlap as f64;
            n = n * fade + noise[length + i] * (1.0 - fade);
        }
        let motor = 0.30 * (2.0 * PI * 187.0 * t).sin()
            + 0.16 * (2.0 * PI * 374.0 * t).sin()
            + 0.08 * (2.0 * PI * 561.0 * t).sin();
        let reels = 1.0 + 0.25 * (2.0 * PI * 23.0 * t).sin();
        *sample = 0.16 * (motor + 2.2 * n) * reels;
    }
    samples
}

fn reject_buzz(rng: &mut GaussianRng) -> Vec<f64> {
    let rate = SYNTH_RATE as f64;
    let dur = 0.28;
    let total = (dur * rate) as usize;
    let mut out = vec![0.0; total];
    let knock = clunk(rng, 0.0, 0.010, 0.55);
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f64 / rate;
        let env = (t / 0.004).min(1.0)
            * if t > dur - 0.06 {
                ((dur - t) / 0.06).clamp(0.0, 1.0)
            } else {
                1.0
            };
        // Classic retro "meeec" error buzz: detuned low reed harmonics + brief plastic tab knock
        let f1 = 152.0;
        let f2 = 160.0;
        let tone = 0.42 * (2.0 * PI * f1 * t).sin()
            + 0.36 * (2.0 * PI * f2 * t).sin()
            + 0.24 * (2.0 * PI * f1 * 2.0 * t).sin()
            + 0.18 * (2.0 * PI * f2 * 3.0 * t).sin()
            + 0.10 * (2.0 * PI * f1 * 5.0 * t).sin();
        let k = knock.get(i).copied().unwrap_or(0.0);
        *sample = 0.72 * env * (tone * 0.65).tanh() + k * 0.5;
    }
    out
}

fn mix_parts(level: f64, parts: &[Vec<f64>]) -> Vec<f64> {
    let length = parts.iter().map(Vec::len).max().unwrap_or(0);
    let mut out = vec![0.0; length];
    for p in parts {
        for (i, &v) in p.iter().enumerate() {
            out[i] += level * v;
        }
    }
    let fade = (SYNTH_RATE as usize) / 200;
    for i in 0..fade.min(length) {
        out[length - 1 - i] *= i as f64 / fade as f64;
    }
    out
}

/// Parses a minimal 16-bit PCM WAV (like `button14.wav`) into mono `f32` samples at its native rate.
fn decode_wav_mono(bytes: &[u8]) -> Option<(u32, Vec<f32>)> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let mut pos = 12usize;
    let mut channels = 1u16;
    let mut sample_rate = SYNTH_RATE;
    let mut bits_per_sample = 16u16;
    let mut data_slice: Option<&[u8]> = None;

    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().ok()?) as usize;
        let body_start = pos + 8;
        let body_end = (body_start + size).min(bytes.len());
        if id == b"fmt " && size >= 16 {
            channels = u16::from_le_bytes(bytes[body_start + 2..body_start + 4].try_into().ok()?);
            sample_rate =
                u32::from_le_bytes(bytes[body_start + 4..body_start + 8].try_into().ok()?);
            bits_per_sample =
                u16::from_le_bytes(bytes[body_start + 14..body_start + 16].try_into().ok()?);
        } else if id == b"data" {
            data_slice = Some(&bytes[body_start..body_end]);
        }
        pos = body_end + (size & 1);
    }

    let data = data_slice?;
    if bits_per_sample != 16 || channels == 0 {
        return None;
    }
    let ch = channels as usize;
    let mut out = Vec::with_capacity(data.len() / (2 * ch));
    for frame in data.chunks_exact(2 * ch) {
        let mut acc = 0.0f32;
        for c in 0..ch {
            let s = i16::from_le_bytes([frame[2 * c], frame[2 * c + 1]]);
            acc += s as f32 / 32768.0;
        }
        out.push(acc / ch as f32);
    }
    Some((sample_rate, out))
}

fn resample_linear(samples: &[f32], from_rate: u32, to_rate: u32) -> Vec<f32> {
    if from_rate == to_rate || samples.is_empty() {
        return samples.to_vec();
    }
    let ratio = from_rate as f64 / to_rate as f64;
    let out_len = ((samples.len() as f64) / ratio).round().max(1.0) as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let src = i as f64 * ratio;
        let idx = src.floor() as usize;
        let frac = (src - idx as f64) as f32;
        let a = samples[idx.min(samples.len() - 1)];
        let b = samples[(idx + 1).min(samples.len() - 1)];
        out.push(a + (b - a) * frac);
    }
    out
}

/// Pre-rendered bank of all mechanical cassette deck noises resampled to the active output rate.
#[derive(Debug, Clone)]
pub struct MechanicBank {
    clips: [Vec<f32>; 7],
}

impl MechanicBank {
    pub fn render_for_rate(output_rate: u32) -> Self {
        let render_one = |sound: MechanicSound| -> Vec<f32> {
            let mut rng = GaussianRng::new((sound as u64) * 7919 + 17);
            let mono_f64 = match sound {
                MechanicSound::Insert => mix_parts(
                    0.55,
                    &[
                        clunk(&mut rng, 0.00, 0.030, 0.9),
                        clunk(&mut rng, 0.075, 0.018, 0.45),
                    ],
                ),
                MechanicSound::Eject => mix_parts(
                    0.46,
                    &[
                        thump(&mut rng, 0.00, 0.06, 260.0, 0.6),
                        thump(&mut rng, 0.09, 0.16, 110.0, 1.0),
                        rattle(&mut rng, 0.12, 0.30),
                    ],
                ),
                MechanicSound::AutoStop => {
                    mix_parts(0.40, &[thump(&mut rng, 0.00, 0.09, 170.0, 1.0)])
                }
                MechanicSound::Reverse => mix_parts(
                    0.50,
                    &[
                        thump(&mut rng, 0.00, 0.05, 300.0, 0.7),
                        thump(&mut rng, 0.20, 0.05, 300.0, 0.7),
                        thump(&mut rng, 0.26, 0.08, 150.0, 0.8),
                    ],
                ),
                MechanicSound::Wind => wind(&mut rng),
                MechanicSound::KeyClick => {
                    if let Some((wav_rate, samples)) = decode_wav_mono(BUTTON_CLICK_WAV) {
                        return resample_linear(&samples, wav_rate, output_rate);
                    }
                    mix_parts(0.45, &[clunk(&mut rng, 0.0, 0.012, 0.9)])
                }
                MechanicSound::Reject => reject_buzz(&mut rng),
            };
            let mono_f32: Vec<f32> = mono_f64
                .into_iter()
                .map(|s| s.clamp(-1.0, 1.0) as f32)
                .collect();
            resample_linear(&mono_f32, SYNTH_RATE, output_rate)
        };

        Self {
            clips: [
                render_one(MechanicSound::Insert),
                render_one(MechanicSound::Eject),
                render_one(MechanicSound::AutoStop),
                render_one(MechanicSound::Reverse),
                render_one(MechanicSound::Wind),
                render_one(MechanicSound::KeyClick),
                render_one(MechanicSound::Reject),
            ],
        }
    }

    pub fn clip(&self, sound: MechanicSound) -> &[f32] {
        &self.clips[sound.index()]
    }
}
