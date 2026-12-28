use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::Instant;

/// Lock-free stereo RMS level meter shared between the real-time `cpal` audio callback and the UI.
pub struct LevelMeter {
    ms_left: AtomicU32,
    ms_right: AtomicU32,
    last_feed_ms: AtomicU64,
    epoch: Instant,
}

impl Default for LevelMeter {
    fn default() -> Self {
        Self::new()
    }
}

impl LevelMeter {
    pub fn new() -> Self {
        Self {
            ms_left: AtomicU32::new(0),
            ms_right: AtomicU32::new(0),
            last_feed_ms: AtomicU64::new(0),
            epoch: Instant::now(),
        }
    }

    /// Feeds interleaved stereo `f32` samples (`-1.0..=1.0`). Zero allocations, lock-free.
    pub fn feed_stereo_f32(&self, interleaved: &[f32]) {
        self.feed_channels_f32(interleaved, 2);
    }

    /// Feeds interleaved multi-channel (mono or stereo+) `f32` samples (`-1.0..=1.0`).
    pub fn feed_channels_f32(&self, interleaved: &[f32], channels: usize) {
        let ch = channels.max(1);
        let frames = interleaved.len() / ch;
        if frames == 0 {
            return;
        }
        let mut sum_l = 0.0f64;
        let mut sum_r = 0.0f64;
        for frame in interleaved.chunks_exact(ch) {
            let l = frame[0] as f64;
            let r = if ch > 1 { frame[1] as f64 } else { l };
            sum_l += l * l;
            sum_r += r * r;
        }
        let left = (sum_l / frames as f64) as f32;
        let right = (sum_r / frames as f64) as f32;
        self.ms_left.store(left.to_bits(), Ordering::Relaxed);
        self.ms_right.store(right.to_bits(), Ordering::Relaxed);
        let now_ms = self.epoch.elapsed().as_millis() as u64 + 1;
        self.last_feed_ms.store(now_ms, Ordering::Relaxed);
    }

    /// Feeds interleaved multi-channel (mono or stereo+) `i16` PCM samples.
    pub fn feed_channels_i16(&self, interleaved: &[i16], channels: usize) {
        let ch = channels.max(1);
        let frames = interleaved.len() / ch;
        if frames == 0 {
            return;
        }
        let mut sum_l = 0.0f64;
        let mut sum_r = 0.0f64;
        for frame in interleaved.chunks_exact(ch) {
            let l = frame[0] as f64 / 32768.0;
            let r = if ch > 1 { frame[1] as f64 / 32768.0 } else { l };
            sum_l += l * l;
            sum_r += r * r;
        }
        let left = (sum_l / frames as f64) as f32;
        let right = (sum_r / frames as f64) as f32;
        self.ms_left.store(left.to_bits(), Ordering::Relaxed);
        self.ms_right.store(right.to_bits(), Ordering::Relaxed);
        let now_ms = self.epoch.elapsed().as_millis() as u64 + 1;
        self.last_feed_ms.store(now_ms, Ordering::Relaxed);
    }

    /// Returns channel level in dBFS (`-90.0..=0.0`), or `-90.0` if idle for > 150 ms.
    pub fn level_db(&self, channel: usize) -> f64 {
        let last = self.last_feed_ms.load(Ordering::Relaxed);
        if last == 0 {
            return -90.0;
        }
        let now_ms = self.epoch.elapsed().as_millis() as u64 + 1;
        if now_ms.saturating_sub(last) > 150 {
            return -90.0;
        }
        let bits = if channel == 0 {
            self.ms_left.load(Ordering::Relaxed)
        } else {
            self.ms_right.load(Ordering::Relaxed)
        };
        let value = f32::from_bits(bits) as f64;
        if value <= 1e-9 {
            -90.0
        } else {
            (10.0 * value.log10()).clamp(-90.0, 6.0)
        }
    }

    pub fn reset(&self) {
        self.ms_left.store(0, Ordering::Relaxed);
        self.ms_right.store(0, Ordering::Relaxed);
        self.last_feed_ms.store(0, Ordering::Relaxed);
    }
}
