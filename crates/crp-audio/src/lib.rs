//! Real-time audio engine, Symphonia decoding (+ ffmpeg fallback), mechanic sound synthesis, level metering, and EBU R 128 loudness.

pub mod decoder;
pub mod engine;
pub mod ffmpeg;
pub mod loudness;
pub mod mechanic;
pub mod metadata;
pub mod meter;
pub mod recorder;

pub use engine::{AudioCommand, AudioEngine, AudioEvent};
pub use loudness::LoudnessManager;
pub use mechanic::{MechanicBank, MechanicSound};
pub use metadata::probe_track_metadata;
pub use meter::LevelMeter;
pub use recorder::AudioRecorder;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mechanic_bank_synthesizes_all_sounds_in_range() {
        let bank = MechanicBank::render_for_rate(44_100);
        for sound in MechanicSound::ALL {
            let clip = bank.clip(sound);
            assert!(!clip.is_empty(), "Sound {:?} must be non-empty", sound);
            assert!(
                clip.iter().all(|s| s.is_finite() && *s >= -1.0 && *s <= 1.0),
                "Sound {:?} has out-of-range sample",
                sound
            );
        }
        assert_eq!(bank.clip(MechanicSound::Wind).len(), 44_100);
    }

    #[test]
    fn level_meter_computes_dbfs() {
        let meter = LevelMeter::new();
        assert_eq!(meter.level_db(0), -90.0);
        let samples = vec![1.0f32; 256];
        meter.feed_stereo_f32(&samples);
        assert!((meter.level_db(0) - 0.0).abs() < 0.05);
        assert!((meter.level_db(1) - 0.0).abs() < 0.05);
    }
}
