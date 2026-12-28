//! Real-time audio engine, Symphonia decoding (+ ffmpeg fallback), mechanic sound synthesis, level metering, and EBU R 128 loudness.

pub mod decoder;
pub mod engine;
pub mod ffmpeg;
pub mod loudness;
pub mod mechanic;
pub mod metadata;
pub mod meter;
pub mod recorder;
pub mod tape_stage;

pub use engine::{AudioCommand, AudioEngine, AudioEvent};
pub use loudness::LoudnessManager;
pub use mechanic::{MechanicBank, MechanicSound};
pub use metadata::probe_track_metadata;
pub use meter::LevelMeter;
pub use recorder::AudioRecorder;
pub use tape_stage::TapeStage;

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

        // Mono i16 feed drives both VU L and VU R equally
        let mono_half: Vec<i16> = vec![16384; 128];
        meter.feed_channels_i16(&mono_half, 1);
        assert!((meter.level_db(0) - (-6.02)).abs() < 0.1);
        assert!((meter.level_db(1) - (-6.02)).abs() < 0.1);
    }

    #[test]
    fn stereo_resampler_preserves_exact_rate_and_soft_clip_bounds() {
        let mut r = recorder::StereoResampler::new(44_100, 48_000);
        let mut total_out_frames = 0usize;
        let mut chunk = vec![0.0f32; 441 * 2];
        let mut out = Vec::new();
        for c in 0..100 {
            for i in 0..441 {
                let t = (c * 441 + i) as f32 / 44_100.0;
                let s = (2.0 * std::f32::consts::PI * 440.0 * t).sin() * 0.5;
                chunk[2 * i] = s;
                chunk[2 * i + 1] = -s;
            }
            r.process(&chunk, &mut out);
            total_out_frames += out.len() / 2;
        }
        // 1.000 second at 44.1 kHz -> 48,000 frames (+/- 2 frames)
        assert!(
            total_out_frames.abs_diff(48_000) <= 2,
            "Expected ~48000 frames, got {total_out_frames}"
        );

        assert_eq!(recorder::soft_clip(0.5), 0.5);
        assert!(recorder::soft_clip(2.0) <= 1.0 && recorder::soft_clip(2.0) > 0.99);
        assert!(recorder::soft_clip(-2.0) >= -1.0 && recorder::soft_clip(-2.0) < -0.99);
    }

    #[test]
    fn tape_stage_bypasses_bit_perfect_and_processes_all_tape_types() {
        use crp_core::model::TapeType;

        // Bit-perfect bypass when disabled
        let mut stage = TapeStage::new(48_000, false, TapeType::Normal, true);
        let mut l = 0.42_f32;
        let mut r = -0.31_f32;
        stage.process_frame(&mut l, &mut r, false, TapeType::Normal, true);
        assert_eq!(l, 0.42_f32);
        assert_eq!(r, -0.31_f32);

        // Active processing across Type I / II / IV produces finite, bounded audio & Dolby lowers hiss
        let measure_silence_rms = |dolby: bool| -> f64 {
            let mut st = TapeStage::new(48_000, true, TapeType::Normal, dolby);
            let mut sum_sq = 0.0f64;
            let n = 12_000;
            for i in 0..n {
                let mut sl = 0.0f32;
                let mut sr = 0.0f32;
                st.process_frame(&mut sl, &mut sr, true, TapeType::Normal, dolby);
                assert!(sl.is_finite() && sr.is_finite());
                if i >= 2000 {
                    sum_sq += (sl as f64) * (sl as f64);
                }
            }
            (sum_sq / (n - 2000) as f64).sqrt()
        };
        let hiss_no_nr = measure_silence_rms(false);
        let hiss_with_nr = measure_silence_rms(true);
        assert!(hiss_no_nr > 1e-4, "Expected audible tape hiss without Dolby NR");
        assert!(
            hiss_with_nr < hiss_no_nr * 0.7,
            "Dolby NR should attenuate hiss (no_nr={hiss_no_nr}, with_nr={hiss_with_nr})"
        );

        for tt in [TapeType::Normal, TapeType::Chrome, TapeType::Metal] {
            let mut st = TapeStage::new(48_000, true, tt, true);
            for i in 0..2048 {
                let s = (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / 48_000.0).sin() * 0.5;
                let (mut sl, mut sr) = (s, s);
                st.process_frame(&mut sl, &mut sr, true, tt, true);
                assert!(sl.is_finite() && sr.is_finite() && sl.abs() < 2.0 && sr.abs() < 2.0);
            }
        }
    }
}
