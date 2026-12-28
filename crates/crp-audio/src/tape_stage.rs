//! Built-in real-time analog cassette tape DSP simulation (inspired by `ro0tf1sh`'s `TapeStage`).
//!
//! Signal chain per stereo frame (zero heap allocations on the audio thread):
//! 1. **Recording stage (2x oversampled with 47-tap half-band windowed-sinc FIR):**
//!    Pre-emphasis high-shelf (3.8 kHz) -> Jiles-Atherton hysteresis + Langevin magnetic saturation
//!    (RK2 solver) with auto-calibrated 1 kHz makeup gain -> de-emphasis high-shelf.
//! 2. **Playback head EQ:**
//!    Head bump peaking filter (+1.6 dB @ 90 Hz), 28 Hz sub-rumble high-pass, and tape-type treble roll-off.
//! 3. **Transport wow & flutter + azimuth wander:**
//!    Periodic + low-passed random speed modulation driving a 4-point Catmull-Rom fractional delay ring.
//! 4. **Tape artifacts & Dolby NR:**
//!    Pink+bright hiss modulated by signal envelope, stochastic short dropouts, -42 dB stereo crosstalk,
//!    and Dolby NR high-shelf (-10 dB above 1.5 kHz).
//!
//! When switched off and faded out (`mix == 0`), audio passes through bit-for-bit untouched.

use crp_core::model::TapeType;
use std::f64::consts::PI;

const JA_A: f64 = 0.063;
const JA_K: f64 = 0.075;
const JA_ALPHA: f64 = 0.0016;
const JA_C: f64 = 0.17;
const LOOP: f64 = 0.22;
const OFFSET: f64 = 0.012;
const EMPHASIS_HZ: f64 = 3800.0;

const BUMP_HZ: f64 = 90.0;
const BUMP_DB: f64 = 1.6;
const BUMP_Q: f64 = 0.7;
const RUMBLE_HZ: f64 = 28.0;

const WOW_HZ: f64 = 0.55;
const FLUTTER_HZ: f64 = 6.5;
const FLUTTER: f64 = 0.0004;
const WOW_RANDOM: f64 = 0.00028;
const WOW_RANDOM_HZ: f64 = 1.2;
const FLUTTER_RANDOM: f64 = 0.00022;
const FLUTTER_RANDOM_HZ: f64 = 24.0;
const AZIMUTH: f64 = 0.06;
const AZIMUTH_HZ: f64 = 0.3;

const DOLBY_DB: f64 = 10.0;
const DOLBY_HZ: f64 = 1500.0;
const CROSSTALK_DB: f64 = -42.0;
const DROPOUT_MIN_DB: f64 = 0.8;
const DROPOUT_MAX_DB: f64 = 3.0;
const DROPOUT_MIN_SECONDS: f64 = 0.025;
const DROPOUT_MAX_SECONDS: f64 = 0.09;

const FADE_SECONDS: f64 = 0.03;

const RING: usize = 4096;
const MASK: usize = RING - 1;
const TAPS: usize = 47;
const HALF_TAPS: usize = 24;
const CENTRE: usize = 11;
const BASE_DELAY: f64 = 40.0;
const SEED: u64 = 0x2545_F491_4F6C_DD1D;

#[derive(Debug, Clone, Copy)]
struct TapeSpec {
    drive: f64,
    emphasis_db: f64,
    lowpass_hz: f64,
    hiss_db: f64,
    wow: f64,
    modulation_db: f64,
    dropout_seconds: f64,
}

fn spec_for(t: TapeType) -> TapeSpec {
    match t {
        TapeType::Normal => TapeSpec {
            drive: 0.62,
            emphasis_db: 10.0,
            lowpass_hz: 13_500.0,
            hiss_db: -60.0,
            wow: 0.0010,
            modulation_db: -44.0,
            dropout_seconds: 25.0,
        },
        TapeType::Chrome => TapeSpec {
            drive: 0.50,
            emphasis_db: 6.5,
            lowpass_hz: 16_000.0,
            hiss_db: -63.0,
            wow: 0.0008,
            modulation_db: -48.0,
            dropout_seconds: 40.0,
        },
        TapeType::Metal => TapeSpec {
            drive: 0.38,
            emphasis_db: 3.5,
            lowpass_hz: 19_000.0,
            hiss_db: -65.0,
            wow: 0.0006,
            modulation_db: -52.0,
            dropout_seconds: 60.0,
        },
    }
}

#[derive(Clone, Copy, Default)]
struct Biquad {
    k: [f64; 5],
}

impl Biquad {
    fn set(&mut self, b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) {
        self.k = [b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0];
    }

    fn peaking(&mut self, hz: f64, db: f64, q: f64, sr: f64) {
        let a = 10.0_f64.powf(db / 40.0);
        let w = 2.0 * PI * hz / sr;
        let alpha = w.sin() / (2.0 * q);
        let c = w.cos();
        self.set(
            1.0 + alpha * a,
            -2.0 * c,
            1.0 - alpha * a,
            1.0 + alpha / a,
            -2.0 * c,
            1.0 - alpha / a,
        );
    }

    fn lowpass(&mut self, hz: f64, sr: f64) {
        let w = 2.0 * PI * hz.min(0.45 * sr) / sr;
        let alpha = w.sin() / 2.0_f64.sqrt();
        let c = w.cos();
        self.set(
            (1.0 - c) * 0.5,
            1.0 - c,
            (1.0 - c) * 0.5,
            1.0 + alpha,
            -2.0 * c,
            1.0 - alpha,
        );
    }

    fn highpass(&mut self, hz: f64, sr: f64) {
        let w = 2.0 * PI * hz / sr;
        let alpha = w.sin() / 2.0_f64.sqrt();
        let c = w.cos();
        self.set(
            (1.0 + c) * 0.5,
            -(1.0 + c),
            (1.0 + c) * 0.5,
            1.0 + alpha,
            -2.0 * c,
            1.0 - alpha,
        );
    }

    fn high_shelf(&mut self, hz: f64, db: f64, sr: f64) {
        let a = 10.0_f64.powf(db / 40.0);
        let w = 2.0 * PI * hz.min(0.45 * sr) / sr;
        let c = w.cos();
        let beta = 2.0 * a.sqrt() * w.sin() / 2.0_f64.sqrt();
        self.set(
            a * ((a + 1.0) + (a - 1.0) * c + beta),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * c),
            a * ((a + 1.0) + (a - 1.0) * c - beta),
            (a + 1.0) - (a - 1.0) * c + beta,
            2.0 * ((a - 1.0) - (a + 1.0) * c),
            (a + 1.0) - (a - 1.0) * c - beta,
        );
    }

    #[inline]
    fn process(&self, state: &mut [f64; 2], x: f64) -> f64 {
        let y = self.k[0] * x + state[0];
        state[0] = self.k[1] * x - self.k[3] * y + state[1];
        state[1] = self.k[2] * x - self.k[4] * y;
        y
    }
}

/// Real-time stereo analog cassette tape DSP processor owned exclusively by the audio output callback.
pub struct TapeStage {
    rate: u32,
    tuned: Option<TapeType>,
    tuned_dolby: bool,
    mix: f64,

    even: [f64; HALF_TAPS],
    middle: f64,
    up: [[f64; 2 * HALF_TAPS]; 2],
    down_first: [[f64; 2 * HALF_TAPS]; 2],
    down_second: [[f64; 2 * HALF_TAPS]; 2],
    line: usize,

    emphasis: Biquad,
    deemphasis: Biquad,
    bump: Biquad,
    rumble: Biquad,
    treble: Biquad,
    dolby_shelf: Biquad,

    emphasis_state: [[f64; 2]; 2],
    deemphasis_state: [[f64; 2]; 2],
    bump_state: [[f64; 2]; 2],
    rumble_state: [[f64; 2]; 2],
    treble_state: [[f64; 2]; 2],
    dolby_state: [[f64; 2]; 2],

    magnet: [f64; 2],
    field_before: [f64; 2],
    field: f64,
    makeup: f64,
    rest_curve: f64,

    ring: Box<[[f64; RING]; 2]>,
    head: usize,
    place: f64,
    wow_phase: f64,
    flutter_phase: f64,
    wow_step: f64,
    flutter_step: f64,
    wow_depth: f64,
    flutter_depth: f64,
    leak: f64,
    wow_noise: f64,
    wow_noise_k: f64,
    wow_noise_gain: f64,
    flutter_noise: f64,
    flutter_noise_k: f64,
    flutter_noise_gain: f64,
    azimuth: f64,
    azimuth_k: f64,
    azimuth_gain: f64,

    pink: [[f64; 3]; 2],
    hiss_before: [f64; 2],
    envelope: [f64; 2],
    hiss_gain: f64,
    modulation: f64,
    envelope_k: f64,
    crosstalk: f64,

    dropout_in: i64,
    dropout_length: u64,
    dropout_at: u64,
    dropout_depth: [f64; 2],

    random: u64,
}

impl TapeStage {
    pub fn new(sample_rate: u32, initial_on: bool, initial_type: TapeType, initial_dolby: bool) -> Self {
        let mut all = [0.0f64; TAPS];
        let mid_idx = (TAPS - 1) / 2;
        let mut sum = 0.0;
        for (i, slot) in all.iter_mut().enumerate() {
            let x = i as i32 - mid_idx as i32;
            let sinc = if x == 0 {
                0.5
            } else if x % 2 == 0 {
                0.0
            } else {
                (PI * x as f64 * 0.5).sin() / (PI * x as f64)
            };
            let window = 0.42
                - 0.5 * (2.0 * PI * i as f64 / (TAPS - 1) as f64).cos()
                + 0.08 * (4.0 * PI * i as f64 / (TAPS - 1) as f64).cos();
            *slot = sinc * window;
            sum += *slot;
        }
        let mut even = [0.0f64; HALF_TAPS];
        for (j, slot) in even.iter_mut().enumerate() {
            *slot = all[2 * j] / sum;
        }
        let middle = all[mid_idx] / sum;

        let mut stage = Self {
            rate: 0,
            tuned: None,
            tuned_dolby: false,
            mix: if initial_on { 1.0 } else { 0.0 },
            even,
            middle,
            up: [[0.0; 2 * HALF_TAPS]; 2],
            down_first: [[0.0; 2 * HALF_TAPS]; 2],
            down_second: [[0.0; 2 * HALF_TAPS]; 2],
            line: 0,
            emphasis: Biquad::default(),
            deemphasis: Biquad::default(),
            bump: Biquad::default(),
            rumble: Biquad::default(),
            treble: Biquad::default(),
            dolby_shelf: Biquad::default(),
            emphasis_state: [[0.0; 2]; 2],
            deemphasis_state: [[0.0; 2]; 2],
            bump_state: [[0.0; 2]; 2],
            rumble_state: [[0.0; 2]; 2],
            treble_state: [[0.0; 2]; 2],
            dolby_state: [[0.0; 2]; 2],
            magnet: [0.0; 2],
            field_before: [0.0; 2],
            field: 1.0,
            makeup: 1.0,
            rest_curve: 0.0,
            ring: Box::new([[0.0; RING]; 2]),
            head: 0,
            place: BASE_DELAY,
            wow_phase: 0.0,
            flutter_phase: 0.0,
            wow_step: 0.0,
            flutter_step: 0.0,
            wow_depth: 0.0,
            flutter_depth: 0.0,
            leak: 0.9999,
            wow_noise: 0.0,
            wow_noise_k: 0.0,
            wow_noise_gain: 0.0,
            flutter_noise: 0.0,
            flutter_noise_k: 0.0,
            flutter_noise_gain: 0.0,
            azimuth: 0.0,
            azimuth_k: 0.0,
            azimuth_gain: 0.0,
            pink: [[0.0; 3]; 2],
            hiss_before: [0.0; 2],
            envelope: [0.0; 2],
            hiss_gain: 0.0,
            modulation: 0.0,
            envelope_k: 0.0,
            crosstalk: 0.0,
            dropout_in: -1,
            dropout_length: 0,
            dropout_at: 0,
            dropout_depth: [0.0; 2],
            random: SEED,
        };
        if sample_rate >= 8000 {
            stage.tune(sample_rate, initial_type, initial_dolby);
        }
        stage
    }

    #[inline]
    fn noise(&mut self) -> f64 {
        let mut x = self.random;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.random = x;
        // Signed double in [-1.0, 1.0)
        ((x as i64) >> 11) as f64 * (1.0 / ((1u64 << 52) as f64))
    }

    fn clear(&mut self) {
        for c in 0..2 {
            self.ring[c].fill(0.0);
            self.up[c].fill(0.0);
            self.down_first[c].fill(0.0);
            self.down_second[c].fill(0.0);
            self.pink[c].fill(0.0);
            self.emphasis_state[c] = [0.0; 2];
            self.deemphasis_state[c] = [0.0; 2];
            self.bump_state[c] = [0.0; 2];
            self.rumble_state[c] = [0.0; 2];
            self.treble_state[c] = [0.0; 2];
            self.dolby_state[c] = [0.0; 2];
            self.magnet[c] = 0.0;
            self.field_before[c] = 0.0;
            self.hiss_before[c] = 0.0;
            self.envelope[c] = 0.0;
            self.dropout_depth[c] = 0.0;
        }
        self.head = 0;
        self.line = 0;
        self.place = BASE_DELAY;
        self.wow_phase = 0.0;
        self.flutter_phase = 0.0;
        self.wow_noise = 0.0;
        self.flutter_noise = 0.0;
        self.azimuth = 0.0;
        self.dropout_length = 0;
        self.dropout_at = 0;
        self.dropout_in = -1;
    }

    #[inline]
    fn langevin_curve(x: f64) -> (f64, f64) {
        let size = x.abs();
        if size < 0.02 {
            let sq = x * x;
            (x * (1.0 / 3.0 - sq / 45.0), 1.0 / 3.0 - sq / 15.0)
        } else if size > 30.0 {
            (x.signum() - 1.0 / x, 1.0 / (x * x))
        } else {
            let e = (2.0 * x).exp();
            let d = e - 1.0;
            ((e + 1.0) / d - 1.0 / x, 1.0 / (x * x) - 4.0 * e / (d * d))
        }
    }

    #[inline]
    fn ja_slope(m: f64, h: f64, dh: f64) -> f64 {
        let q = (h + JA_ALPHA * m) / JA_A;
        let (without, raw_slope) = Self::langevin_curve(q);
        let without_slope = raw_slope / JA_A;
        let direction = if dh >= 0.0 { 1.0 } else { -1.0 };
        let distance = without - m;
        let mut pinned = 0.0;
        if distance * direction > 0.0 {
            let denom = (1.0 - JA_C) * direction * JA_K - JA_ALPHA * distance;
            if denom.abs() > 1e-12 {
                pinned = (1.0 - JA_C) * distance / denom;
            }
        }
        (pinned + JA_C * without_slope) / (1.0 - JA_C * JA_ALPHA * without_slope) * dh
    }

    #[inline]
    fn magnetise(&mut self, c: usize, x: f64) -> f64 {
        let h = (x + OFFSET) * self.field;
        let before = self.field_before[c];
        let dh = h - before;
        let mut m = self.magnet[c];

        let k1 = Self::ja_slope(m, before, dh);
        m += Self::ja_slope(m + k1 * 0.5, before + dh * 0.5, dh);

        if !(m > -1.0 && m < 1.0) {
            m = if m.is_nan() { 0.0 } else { m.signum() * 0.999 };
        }
        self.magnet[c] = m;
        self.field_before[c] = h;

        let (lang_h, _) = Self::langevin_curve(h / JA_A);
        (1.0 - LOOP) * (lang_h - self.rest_curve) + LOOP * m
    }

    fn tune(&mut self, sample_rate: u32, tape_type: TapeType, dolby: bool) {
        if sample_rate != self.rate {
            self.clear();
        }
        let keep_rng = self.random;
        let sr = sample_rate as f64;
        let doubled = 2.0 * sr;
        let t = spec_for(tape_type);

        self.rate = sample_rate;
        self.tuned = Some(tape_type);
        self.tuned_dolby = dolby;

        self.emphasis.high_shelf(EMPHASIS_HZ, t.emphasis_db, doubled);
        self.deemphasis.high_shelf(EMPHASIS_HZ, -t.emphasis_db, doubled);
        self.bump.peaking(BUMP_HZ, BUMP_DB, BUMP_Q, sr);
        self.rumble.highpass(RUMBLE_HZ, sr);
        self.treble.lowpass(t.lowpass_hz, sr);
        self.dolby_shelf
            .high_shelf(DOLBY_HZ, if dolby { -DOLBY_DB } else { 0.0 }, sr);

        self.field = t.drive * 3.0 * JA_A;
        self.rest_curve = Self::langevin_curve(OFFSET * self.field / JA_A).0;

        // Auto-calibrate 1 kHz -20 dB makeup gain so ordinary listening stays unity gain
        let magnet_was = self.magnet;
        let field_was = self.field_before;
        let mut sine = 0.0;
        let mut cosine = 0.0;
        let length = (sample_rate as usize * 2) / 10;
        self.magnet[0] = 0.0;
        self.field_before[0] = 0.0;
        self.makeup = 1.0;

        for i in 0..(2 * length) {
            let angle = 2.0 * PI * 1000.0 * i as f64 / doubled;
            let y = self.magnetise(0, 0.1 * angle.sin());
            if i >= length {
                sine += y * angle.sin();
                cosine += y * angle.cos();
            }
        }
        let measured = 2.0 * (sine * sine + cosine * cosine).sqrt() / length.max(1) as f64;
        self.makeup = if measured > 1e-9 { 0.1 / measured } else { 1.0 };
        self.magnet = magnet_was;
        self.field_before = field_was;

        // Transport modulation parameters
        let normal_wow = spec_for(TapeType::Normal).wow;
        self.wow_step = 2.0 * PI * WOW_HZ / sr;
        self.flutter_step = 2.0 * PI * FLUTTER_HZ / sr;
        self.wow_depth = t.wow;
        self.flutter_depth = FLUTTER;
        self.leak = 1.0 - 1.0 / (4.0 * sr);

        self.wow_noise_k = 1.0 - (-2.0 * PI * WOW_RANDOM_HZ / sr).exp();
        self.wow_noise_gain =
            WOW_RANDOM * t.wow / normal_wow / (self.wow_noise_k / (2.0 - self.wow_noise_k) / 3.0).sqrt();
        self.flutter_noise_k = 1.0 - (-2.0 * PI * FLUTTER_RANDOM_HZ / sr).exp();
        self.flutter_noise_gain =
            FLUTTER_RANDOM / (self.flutter_noise_k / (2.0 - self.flutter_noise_k) / 3.0).sqrt();
        self.azimuth_k = 1.0 - (-2.0 * PI * AZIMUTH_HZ / sr).exp();
        self.azimuth_gain = AZIMUTH * sr / 48_000.0
            / (self.azimuth_k / (2.0 - self.azimuth_k) / 3.0).sqrt()
            / 2.5;

        // Calibrate hiss RMS floor against the generator itself
        let pink_was = self.pink;
        let hiss_was = self.hiss_before;
        let dolby_was = self.dolby_state;
        self.hiss_gain = 1.0;
        self.pink[0] = [0.0; 3];
        self.dolby_state[0] = [0.0; 2];
        self.hiss_before[0] = 0.0;
        self.dolby_shelf.high_shelf(DOLBY_HZ, 0.0, sr);
        self.random = SEED ^ 0x5DEE_CE66D;

        let mut power = 0.0;
        let warmup = sample_rate as usize / 10;
        for i in 0..sample_rate as usize {
            let y = self.hiss(0, 1.0);
            if i >= warmup {
                power += y * y;
            }
        }
        let denom = (sample_rate as usize).saturating_sub(warmup).max(1) as f64;
        self.hiss_gain = 10.0_f64.powf(t.hiss_db / 20.0) / (power / denom).sqrt().max(1e-12);
        self.dolby_shelf
            .high_shelf(DOLBY_HZ, if dolby { -DOLBY_DB } else { 0.0 }, sr);

        self.pink = pink_was;
        self.dolby_state = dolby_was;
        self.hiss_before = hiss_was;
        self.random = keep_rng;

        self.modulation = 10.0_f64.powf((t.modulation_db - t.hiss_db) / 20.0);
        self.envelope_k = 1.0 - (-1.0 / (0.02 * sr)).exp();
        self.crosstalk = 10.0_f64.powf(CROSSTALK_DB / 20.0);
    }

    #[inline]
    fn hiss(&mut self, c: usize, level: f64) -> f64 {
        let white = self.noise();
        let p = &mut self.pink[c];
        p[0] = 0.99765 * p[0] + white * 0.0990460;
        p[1] = 0.96300 * p[1] + white * 0.2965164;
        p[2] = 0.57000 * p[2] + white * 1.0526913;
        let y = (p[0] + p[1] + p[2] + white * 0.1848) * 0.35 + (white - 0.5 * self.hiss_before[c]);
        self.hiss_before[c] = white;
        self.dolby_shelf.process(&mut self.dolby_state[c], y) * self.hiss_gain * level
    }

    fn next_dropout(&mut self) -> i64 {
        let drop_secs = spec_for(self.tuned.unwrap_or(TapeType::Normal)).dropout_seconds;
        let u = self.noise().abs().max(1e-9);
        (-u.ln() * drop_secs * self.rate as f64) as i64 + (self.rate as i64 / 2)
    }

    #[inline]
    fn transport(&mut self) {
        let n1 = self.noise();
        let n2 = self.noise();
        let n3 = self.noise();
        self.wow_noise += self.wow_noise_k * (n1 - self.wow_noise);
        self.flutter_noise += self.flutter_noise_k * (n2 - self.flutter_noise);
        self.azimuth += self.azimuth_k * (n3 - self.azimuth);

        let speed = self.wow_depth * self.wow_phase.sin()
            + self.flutter_depth * self.flutter_phase.sin()
            + self.wow_noise_gain * self.wow_noise
            + self.flutter_noise_gain * self.flutter_noise;

        self.wow_phase += self.wow_step;
        self.flutter_phase += self.flutter_step;
        if self.wow_phase > 2.0 * PI {
            self.wow_phase -= 2.0 * PI;
        }
        if self.flutter_phase > 2.0 * PI {
            self.flutter_phase -= 2.0 * PI;
        }

        self.place = (BASE_DELAY + (self.place - BASE_DELAY) * self.leak - speed)
            .clamp(4.0, (RING - 8) as f64);

        if self.dropout_in < 0 {
            self.dropout_in = self.next_dropout();
        }
        if self.dropout_at >= self.dropout_length {
            self.dropout_in -= 1;
            if self.dropout_in <= 0 {
                let dlen = (DROPOUT_MIN_SECONDS
                    + (DROPOUT_MAX_SECONDS - DROPOUT_MIN_SECONDS) * self.noise().abs())
                    * self.rate as f64;
                self.dropout_length = dlen.max(1.0) as u64;
                self.dropout_at = 0;

                let db = DROPOUT_MIN_DB + (DROPOUT_MAX_DB - DROPOUT_MIN_DB) * self.noise().abs();
                let atten = 1.0 - 10.0_f64.powf(-db / 20.0);
                for c in 0..2 {
                    self.dropout_depth[c] = atten * (0.35 + 0.65 * self.noise().abs());
                }
                self.dropout_in = self.next_dropout();
            }
        } else {
            self.dropout_at += 1;
        }
    }

    #[inline]
    fn record_sample(&mut self, c: usize, s: f64) -> f64 {
        let pre = self.emphasis.process(&mut self.emphasis_state[c], s);
        let mag = self.magnetise(c, pre) * self.makeup;
        self.deemphasis.process(&mut self.deemphasis_state[c], mag)
    }

    #[inline]
    fn through(&mut self, c: usize, x: f64) -> f64 {
        let at = self.line + HALF_TAPS;
        self.up[c][self.line] = x;
        self.up[c][at] = x;

        let mut between = 0.0;
        for j in 0..HALF_TAPS {
            between += self.even[j] * self.up[c][at - j];
        }
        let mid_x = self.up[c][at - CENTRE];

        let first = self.record_sample(c, 2.0 * between);
        let second = self.record_sample(c, 2.0 * self.middle * mid_x);

        self.down_first[c][self.line] = first;
        self.down_first[c][at] = first;
        self.down_second[c][self.line] = second;
        self.down_second[c][at] = second;

        let mut recorded = 0.0;
        for j in 0..HALF_TAPS {
            recorded += self.even[j] * self.down_second[c][at - j];
        }
        recorded += self.middle * self.down_first[c][at - CENTRE];

        let mut s = self.bump.process(&mut self.bump_state[c], recorded);
        s = self.rumble.process(&mut self.rumble_state[c], s);
        s = self.treble.process(&mut self.treble_state[c], s);

        self.ring[c][self.head] = s;
        let az = if c == 1 { self.azimuth_gain * self.azimuth } else { 0.0 };
        let where_pos = self.head as f64 - self.place - az;
        let whole = where_pos.floor() as isize;
        let f = where_pos - whole as f64;
        let r = &self.ring[c];
        let p0 = r[((whole - 1) as usize) & MASK];
        let p1 = r[(whole as usize) & MASK];
        let p2 = r[((whole + 1) as usize) & MASK];
        let p3 = r[((whole + 2) as usize) & MASK];
        let mut played = p1
            + 0.5
                * f
                * (p2 - p0
                    + f * (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3
                        + f * (3.0 * (p1 - p2) + p3 - p0)));

        if self.dropout_at < self.dropout_length && self.dropout_length > 0 {
            let dip = self.dropout_depth[c]
                * 0.5
                * (1.0 - (2.0 * PI * self.dropout_at as f64 / self.dropout_length as f64).cos());
            played *= 1.0 - dip;
        }

        self.envelope[c] += self.envelope_k * (played.abs() - self.envelope[c]);
        let level = 1.0 + self.modulation * self.envelope[c];
        played + self.hiss(c, level)
    }

    /// Processes a single stereo `f32` frame in-place. Bit-perfect passthrough when `enabled == false` and faded out.
    #[inline]
    pub fn process_frame(
        &mut self,
        left: &mut f32,
        right: &mut f32,
        enabled: bool,
        tape_type: TapeType,
        dolby: bool,
    ) {
        if !enabled && self.mix <= 0.0 {
            return;
        }
        if self.rate < 8000 {
            return;
        }
        if self.tuned != Some(tape_type) || self.tuned_dolby != dolby {
            self.tune(self.rate, tape_type, dolby);
        }

        let fade = 1.0 / (FADE_SECONDS * self.rate as f64);
        let dry_l = *left as f64;
        let dry_r = *right as f64;

        self.transport();
        let wl = self.through(0, dry_l);
        let wr = self.through(1, dry_r);

        let wet_l = wl + self.crosstalk * wr;
        let wet_r = wr + self.crosstalk * wl;

        if self.mix >= 1.0 {
            *left = wet_l as f32;
            *right = wet_r as f32;
        } else {
            *left = (dry_l + self.mix * (wet_l - dry_l)) as f32;
            *right = (dry_r + self.mix * (wet_r - dry_r)) as f32;
        }

        self.head = (self.head + 1) & MASK;
        self.line = (self.line + 1) % HALF_TAPS;
        if enabled {
            self.mix = (self.mix + fade).min(1.0);
        } else {
            self.mix = (self.mix - fade).max(0.0);
        }
    }
}
