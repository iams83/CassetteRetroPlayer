use crp_audio::LevelMeter;
use crp_core::i18n::{Language, tr};
use crp_core::model::{Cassette, DeckSettings, Side, Track, TransportStatus};
use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::time::Instant;

const REF_W: f32 = 1034.0;
const REF_H: f32 = 196.0;
const ZERO_VU_DB: f64 = -11.0;
const NEEDLE_SECONDS: f64 = 0.075;
const REC_HOLD_SECONDS: f32 = 1.0;

#[derive(Debug, Clone)]
pub enum DeckUiAction {
    Eject,
    Stop,
    Rewind,
    Play,
    Ffwd,
    Pause,
    Reverse,
    TrackSearch(i32),
    ResetCounter,
    ToggleMemoryStop,
    CycleAutoReverse,
    ToggleSounds,
    ToggleLevelling,
    ToggleCase,
    OpenSearch,
    ToggleRecord,
    RecordBlocked,
    CycleRecordSource,
    ToggleTapeSound,
    CycleTapeType,
    ToggleDolbyNr,
    SetVolume(u8),
}

pub struct DeckPanelState {
    needle: [f64; 2],
    peak_until: [Option<Instant>; 2],
    last_tick: Instant,
    pub counter_zero: f64,
    pub counter_side: Option<(usize, Side)>,
    rec_hold_started: Option<Instant>,
    rec_reject_at: Option<Instant>,
    rec_reject_latched_down: bool,
}

impl Default for DeckPanelState {
    fn default() -> Self {
        Self {
            needle: [0.0, 0.0],
            peak_until: [None, None],
            last_tick: Instant::now(),
            counter_zero: 0.0,
            counter_side: None,
            rec_hold_started: None,
            rec_reject_at: None,
            rec_reject_latched_down: false,
        }
    }
}

impl DeckPanelState {
    pub fn tick_meters(&mut self, meter: &LevelMeter) -> bool {
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f64().clamp(0.0, 0.1);
        self.last_tick = now;
        let alpha = 1.0 - (-dt / NEEDLE_SECONDS).exp();
        let mut animating = false;

        for ch in 0..2 {
            let db = meter.level_db(ch);
            // Map dB into needle deflection: -30 dB -> 0.0, ZERO_VU_DB (-11) -> 1.0, +3 VU -> 1.25
            let target = if db <= -42.0 {
                0.0
            } else {
                let vu = db - ZERO_VU_DB;
                ((vu + 20.0) / 20.0).clamp(0.0, 1.28)
            };
            if target >= 1.05 {
                self.peak_until[ch] = Some(now + std::time::Duration::from_millis(650));
            }
            let prev = self.needle[ch];
            self.needle[ch] += (target - prev) * alpha;
            if self.needle[ch] < 0.001 && target == 0.0 {
                self.needle[ch] = 0.0;
            }
            if (self.needle[ch] - prev).abs() > 0.0005 || self.peak_until[ch].is_some_and(|t| now < t)
            {
                animating = true;
            }
        }
        animating
    }

    /// Reading of a real mechanical tape counter: counts turns of the take-up reel
    /// (fast when empty, slower when full; 1 count per 2 turns).
    pub fn raw_counter(&self, cassette: Option<&Cassette>) -> f64 {
        let Some(c) = cassette else {
            return 0.0;
        };
        let side = c.current_side_ref();
        Self::counter_reading(side.position_seconds(), side.duration_seconds())
    }

    pub fn counter_reading(position: f64, duration: f64) -> f64 {
        if duration <= 0.0 || position <= 0.0 {
            return 0.0;
        }
        const HUB: f64 = 0.011;
        const FULL: f64 = 0.025;
        const SPEED: f64 = 0.0476;
        let thickness = std::f64::consts::PI * (FULL * FULL - HUB * HUB) / (SPEED * duration);
        let radius = (HUB * HUB + SPEED * thickness * position.min(duration) / std::f64::consts::PI).sqrt();
        (radius - HUB) / thickness / 2.0
    }

    pub fn display_counter(&self, cassette: Option<&Cassette>) -> f64 {
        let raw = self.raw_counter(cassette) - self.counter_zero;
        ((raw % 1000.0) + 1000.0) % 1000.0
    }

    pub fn reset_counter(&mut self, cassette: Option<&Cassette>, cassette_idx: Option<usize>) {
        self.counter_zero = self.raw_counter(cassette);
        self.counter_side = cassette.and_then(|c| cassette_idx.map(|i| (i, c.current_side)));
    }
}

#[allow(clippy::too_many_arguments)]
pub fn show_deck_panel(
    ui: &mut Ui,
    state: &mut DeckPanelState,
    cassette: Option<&Cassette>,
    status: TransportStatus,
    paused: bool,
    recording: bool,
    case_shown: bool,
    settings: &DeckSettings,
    loudness_pending: usize,
    lang: Language,
) -> Vec<DeckUiAction> {
    let mut actions = Vec::new();
    let avail_w = ui.available_width().max(480.0);
    let scale = (avail_w / REF_W).clamp(0.55, 1.35);
    let panel_w = REF_W * scale;
    let panel_h = REF_H * scale;

    let (outer_rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, panel_h + 10.0), Sense::hover());
    let origin = Pos2::new(
        outer_rect.center().x - panel_w * 0.5,
        outer_rect.top() + 5.0,
    );
    let rect = Rect::from_min_size(origin, Vec2::new(panel_w, panel_h));
    let p = ui.painter().clone();

    let p = &p;
    p.rect_filled(rect, CornerRadius::same((6.0 * scale) as u8), Color32::from_rgb(36, 38, 43));
    // Subtle brushed metal horizontal bands
    let bands = 14;
    for i in 0..bands {
        let y0 = rect.top() + (i as f32 / bands as f32) * rect.height();
        let y1 = rect.top() + ((i + 1) as f32 / bands as f32) * rect.height();
        let shade = 44 - (i * 14 / bands) as u8 + if i % 2 == 0 { 2 } else { 0 };
        p.rect_filled(
            Rect::from_min_max(Pos2::new(rect.left() + 2.0, y0), Pos2::new(rect.right() - 2.0, y1)),
            CornerRadius::ZERO,
            Color32::from_rgb(shade, shade + 2, shade + 6),
        );
    }
    p.rect_stroke(
        rect,
        CornerRadius::same((6.0 * scale) as u8),
        Stroke::new(1.5_f32, Color32::from_rgb(78, 82, 90)),
        StrokeKind::Inside,
    );

    let to_rect = |x: f32, y: f32, w: f32, h: f32| -> Rect {
        Rect::from_min_size(
            Pos2::new(origin.x + x * scale, origin.y + y * scale),
            Vec2::new(w * scale, h * scale),
        )
    };

    // ── 1. Mechanical Tape Counter & Time Bay (Left) ────────────────────────────
    let counter_box = to_rect(16.0, 10.0, 178.0, 114.0);
    p.rect_filled(counter_box, CornerRadius::same(4), Color32::from_rgb(20, 21, 24));
    p.rect_stroke(counter_box, CornerRadius::same(4), Stroke::new(1.0_f32, Color32::from_rgb(66, 70, 78)), StrokeKind::Inside);

    p.text(
        Pos2::new(origin.x + 26.0 * scale, origin.y + 20.0 * scale),
        Align2::LEFT_CENTER,
        "TAPE COUNTER",
        FontId::proportional(9.5 * scale),
        Color32::from_rgb(152, 156, 166),
    );

    // 3-digit rolling mechanical drum counter on flat dark background
    let drum_rect = to_rect(24.0, 28.0, 96.0, 38.0);
    p.rect_filled(drum_rect, CornerRadius::same(4), Color32::from_rgb(13, 14, 17));
    p.rect_stroke(drum_rect, CornerRadius::same(4), Stroke::new(1.2_f32, Color32::from_rgb(64, 68, 76)), StrokeKind::Inside);

    let counter_val = state.display_counter(cassette);
    let whole = counter_val.floor() as u32;
    let roll = (counter_val - counter_val.floor()) as f32;
    let digits = [(whole / 100) % 10, (whole / 10) % 10, whole % 10];
    let rolls = [
        if digits[1] == 9 && digits[2] == 9 { roll } else { 0.0 },
        if digits[2] == 9 { roll } else { 0.0 },
        roll,
    ];

    let inner_pad = 3.0 * scale;
    let wheel_gap = 2.0 * scale;
    let wheel_w = (drum_rect.width() - inner_pad * 2.0 - wheel_gap * 2.0) / 3.0;
    let wheel_h = drum_rect.height() - inner_pad * 2.0;

    for i in 0..3 {
        let wx = drum_rect.left() + inner_pad + i as f32 * (wheel_w + wheel_gap);
        let wy = drum_rect.top() + inner_pad;
        let wheel_rect = Rect::from_min_size(Pos2::new(wx, wy), Vec2::new(wheel_w, wheel_h));

        // Flat dark wheel background
        p.rect_filled(wheel_rect, CornerRadius::same(2), Color32::from_rgb(18, 20, 24));

        // Clipped rolling digits: current moves UP as counter increases, next rises from bottom
        let clipped = p.with_clip_rect(wheel_rect);
        let d_cur = digits[i];
        let d_next = (d_cur + 1) % 10;
        let d_prev = (d_cur + 9) % 10;
        let r_frac = rolls[i];
        let digit_col = if i == 2 {
            Color32::from_rgb(242, 86, 82) // Crisp light coral-red units digit on dark
        } else {
            Color32::from_rgb(236, 240, 246)
        };
        let font = FontId::monospace(23.0 * scale);
        let pitch_y = wheel_h * 0.92;
        let cy = wheel_rect.center().y;

        clipped.text(
            Pos2::new(wheel_rect.center().x, cy - (1.0 + r_frac) * pitch_y),
            Align2::CENTER_CENTER,
            format!("{d_prev}"),
            font.clone(),
            digit_col,
        );
        clipped.text(
            Pos2::new(wheel_rect.center().x, cy - r_frac * pitch_y),
            Align2::CENTER_CENTER,
            format!("{d_cur}"),
            font.clone(),
            digit_col,
        );
        clipped.text(
            Pos2::new(wheel_rect.center().x, cy + (1.0 - r_frac) * pitch_y),
            Align2::CENTER_CENTER,
            format!("{d_next}"),
            font,
            digit_col,
        );

        p.rect_stroke(wheel_rect, CornerRadius::same(2), Stroke::new(0.9_f32, Color32::from_rgb(44, 48, 56)), StrokeKind::Inside);
    }

    if micro_key(ui, to_rect(126.0, 29.0, 58.0, 17.0), "RESET", false, Color32::from_rgb(180, 184, 192), scale, tr(lang, "Reset tape counter to 000 (Key 0)")) {
        actions.push(DeckUiAction::ResetCounter);
    }
    if micro_key(ui, to_rect(126.0, 49.0, 58.0, 17.0), "MEM", settings.memory_stop, Color32::from_rgb(255, 176, 0), scale, tr(lang, "Memory stop: rewind stops at 000")) {
        actions.push(DeckUiAction::ToggleMemoryStop);
    }

    // Elapsed & Remaining digital time readout
    let (elapsed, remaining) = if let Some(c) = cassette {
        let s = c.current_side_ref();
        let pos = s.position_seconds();
        let rem = (s.duration_seconds() - pos).max(0.0);
        (format_mmss(pos), format!("-{}", format_mmss(rem)))
    } else {
        ("--:--".to_string(), "---:--".to_string())
    };
    let time_rect = to_rect(24.0, 72.0, 160.0, 44.0);
    p.rect_filled(time_rect, CornerRadius::same(3), Color32::from_rgb(13, 16, 18));
    p.text(
        Pos2::new(time_rect.left() + 8.0 * scale, time_rect.center().y - 8.0 * scale),
        Align2::LEFT_CENTER,
        "ELAPSED",
        FontId::proportional(8.5 * scale),
        Color32::from_rgb(120, 130, 140),
    );
    p.text(
        Pos2::new(time_rect.right() - 8.0 * scale, time_rect.center().y - 8.0 * scale),
        Align2::RIGHT_CENTER,
        "REMAIN",
        FontId::proportional(8.5 * scale),
        Color32::from_rgb(120, 130, 140),
    );
    p.text(
        Pos2::new(time_rect.left() + 8.0 * scale, time_rect.center().y + 8.0 * scale),
        Align2::LEFT_CENTER,
        &elapsed,
        FontId::monospace(15.5 * scale),
        Color32::from_rgb(255, 184, 52),
    );
    p.text(
        Pos2::new(time_rect.right() - 8.0 * scale, time_rect.center().y + 8.0 * scale),
        Align2::RIGHT_CENTER,
        &remaining,
        FontId::monospace(15.5 * scale),
        Color32::from_rgb(212, 156, 56),
    );

    // ── 2. Dual Glass Backlit Analog VU Meters (Center-Left) ────────────────────
    let now = Instant::now();
    for ch in 0..2 {
        let vu_x = 204.0 + ch as f32 * 164.0;
        let vu_rect = to_rect(vu_x, 10.0, 156.0, 114.0);
        let peak_on = state.peak_until[ch].is_some_and(|t| now < t);
        paint_vu_meter(p, vu_rect, ch, state.needle[ch] as f32, peak_on, scale);
    }

    // ── 3. Track Display & Tactical Deck Switches (Center-Right) ────────────────
    let disp_rect = to_rect(534.0, 10.0, 412.0, 56.0);
    p.rect_filled(disp_rect, CornerRadius::same(4), Color32::from_rgb(12, 15, 18));
    p.rect_stroke(disp_rect, CornerRadius::same(4), Stroke::new(1.0_f32, Color32::from_rgb(66, 72, 80)), StrokeKind::Inside);

    let write_protected = cassette.is_some_and(|c| c.write_protected);
    if recording || write_protected {
        state.rec_hold_started = None;
    }
    let rec_hold_progress = if recording || write_protected {
        None
    } else {
        state
            .rec_hold_started
            .map(|t0| (t0.elapsed().as_secs_f32() / REC_HOLD_SECONDS).clamp(0.0, 1.0))
    };
    let rec_reject_banner = state
        .rec_reject_at
        .is_some_and(|t0| t0.elapsed().as_secs_f32() < 2.2);

    let (line1, line2, badge, track_num_badge) = if rec_reject_banner {
        (
            "WRITE PROTECTED".to_string(),
            "Disable read-only tab in Edit content".to_string(),
            "LOCK".to_string(),
            String::new(),
        )
    } else if let Some(hold_p) = rec_hold_progress {
        if hold_p >= 1.0 {
            (
                "READY — RELEASE REC".to_string(),
                "Release mouse button to start recording".to_string(),
                "RDY".to_string(),
                String::new(),
            )
        } else {
            let secs_left = ((1.0 - hold_p) * REC_HOLD_SECONDS).ceil().max(1.0) as u32;
            (
                format!("HOLD REC TO RECORD ({secs_left}s)..."),
                "Keep holding until the red circle completes".to_string(),
                "ARM".to_string(),
                String::new(),
            )
        }
    } else if recording {
        (
            "RECORDING IN PROGRESS".to_string(),
            "Press REC or STOP to finish take".to_string(),
            "REC".to_string(),
            String::new(),
        )
    } else if let Some(c) = cassette {
        let side = c.current_side_ref();
        let side_tag = format!("SIDE {}", c.current_side.as_str());
        let total_audio = side.audio_track_count();
        let (t1, t2, tnum) = match side.current_track() {
            Some((cur_idx, Track::Audio(m), _)) => {
                let audio_ordinal = side.tracks[..=cur_idx]
                    .iter()
                    .filter(|t| matches!(t, Track::Audio(_)))
                    .count();
                let title = m.display_title();
                let sub = if !m.artist.is_empty() {
                    if !m.album.is_empty() {
                        format!("{}  ·  {}", m.artist, m.album)
                    } else {
                        m.artist.clone()
                    }
                } else {
                    c.display_name().to_string()
                };
                (title, sub, format!("{:02}/{:02}", audio_ordinal, total_audio))
            }
            Some((_, Track::Blank { .. }, _)) => (
                "— Blank Tape —".to_string(),
                c.display_name().to_string(),
                if total_audio > 0 {
                    format!("--/{:02}", total_audio)
                } else {
                    "BLANK".to_string()
                },
            ),
            None => (c.display_name().to_string(), "Empty side".to_string(), String::new()),
        };
        (t1, t2, side_tag, tnum)
    } else {
        (
            "NO CASSETTE LOADED".to_string(),
            "Select a cassette from the shelf or drop audio files".to_string(),
            "IDLE".to_string(),
            String::new(),
        )
    };

    // Side/status badge + track number underneath
    let badge_rect = Rect::from_min_size(
        Pos2::new(disp_rect.left() + 8.0 * scale, disp_rect.top() + 8.0 * scale),
        Vec2::new(56.0 * scale, 18.0 * scale),
    );
    let badge_col = if recording || rec_hold_progress.is_some() || rec_reject_banner {
        Color32::from_rgb(229, 72, 77)
    } else if status == TransportStatus::Play && !paused {
        Color32::from_rgb(83, 215, 105)
    } else {
        Color32::from_rgb(255, 176, 0)
    };
    p.rect_filled(badge_rect, CornerRadius::same(3), Color32::from_rgb(26, 30, 36));
    p.rect_stroke(badge_rect, CornerRadius::same(3), Stroke::new(1.0_f32, badge_col), StrokeKind::Inside);
    p.text(
        badge_rect.center(),
        Align2::CENTER_CENTER,
        &badge,
        FontId::monospace(10.0 * scale),
        badge_col,
    );
    if !track_num_badge.is_empty() {
        p.text(
            Pos2::new(badge_rect.center().x, disp_rect.top() + 39.0 * scale),
            Align2::CENTER_CENTER,
            &track_num_badge,
            FontId::monospace(10.0 * scale),
            Color32::from_rgb(154, 166, 180),
        );
    }

    let text_x = disp_rect.left() + 72.0 * scale;
    let disp_clip = p.with_clip_rect(disp_rect.shrink(4.0 * scale));
    disp_clip.text(
        Pos2::new(text_x, disp_rect.top() + 17.0 * scale),
        Align2::LEFT_CENTER,
        truncate_display(&line1, 36),
        FontId::proportional(13.5 * scale),
        if recording || rec_hold_progress.is_some() || rec_reject_banner {
            Color32::from_rgb(255, 110, 110)
        } else {
            Color32::from_rgb(255, 198, 92)
        },
    );
    disp_clip.text(
        Pos2::new(text_x, disp_rect.top() + 39.0 * scale),
        Align2::LEFT_CENTER,
        truncate_display(&line2, 44),
        FontId::proportional(11.0 * scale),
        Color32::from_rgb(160, 172, 184),
    );

    // Tactical switches row below track display
    let sw_y = 74.0;
    let sw_h = 22.0;
    let sw_y2 = 100.0;

    let ar_label = format!("REV:{}", settings.auto_reverse.short_label());
    if micro_key(
        ui,
        to_rect(534.0, sw_y, 86.0, sw_h),
        &ar_label,
        settings.auto_reverse != crp_core::model::AutoReverse::Off,
        Color32::from_rgb(83, 215, 105),
        scale,
        tr(lang, "Auto Reverse mode: OFF / ONCE / LOOP"),
    ) {
        actions.push(DeckUiAction::CycleAutoReverse);
    }
    if micro_key(ui, to_rect(626.0, sw_y, 68.0, sw_h), "|<<", false, Color32::from_rgb(190, 196, 204), scale, tr(lang, "Track Search Back (Page Up)")) {
        actions.push(DeckUiAction::TrackSearch(-1));
    }
    if micro_key(ui, to_rect(700.0, sw_y, 68.0, sw_h), ">>|", false, Color32::from_rgb(190, 196, 204), scale, tr(lang, "Track Search Forward (Page Down)")) {
        actions.push(DeckUiAction::TrackSearch(1));
    }
    if micro_key(ui, to_rect(774.0, sw_y, 82.0, sw_h), "LIST", case_shown, Color32::from_rgb(255, 176, 0), scale, tr(lang, "Open/close cassette case inlay tracklist (Key I)")) {
        actions.push(DeckUiAction::ToggleCase);
    }
    if micro_key(ui, to_rect(862.0, sw_y, 84.0, sw_h), "FIND", false, Color32::from_rgb(120, 195, 255), scale, tr(lang, "Find a track in this cassette (Ctrl+F)")) {
        actions.push(DeckUiAction::OpenSearch);
    }

    // Second row of tactical switches: SND | LVL | IN:SYS/MIC/S+M | TAPE | TYPE I/II/IV | DOLBY
    if micro_key(ui, to_rect(534.0, sw_y2, 52.0, sw_h), "SND", settings.mechanic_sounds, Color32::from_rgb(255, 176, 0), scale, tr(lang, "Toggle synthesized mechanism & button noises")) {
        actions.push(DeckUiAction::ToggleSounds);
    }
    let lvl_tip = if loudness_pending > 0 {
        format!("{} ({loudness_pending})", tr(lang, "EBU R 128 loudness levelling: keeps all tracks at balanced loudness"))
    } else {
        tr(lang, "EBU R 128 loudness levelling: keeps all tracks at balanced loudness").to_string()
    };
    let lvl_label = if loudness_pending > 0 { "LVL*" } else { "LVL" };
    if micro_key(ui, to_rect(592.0, sw_y2, 56.0, sw_h), lvl_label, settings.levelling, Color32::from_rgb(83, 215, 105), scale, &lvl_tip) {
        actions.push(DeckUiAction::ToggleLevelling);
    }
    let rec_src_active = settings.record_source != crp_core::model::RecordSource::System;
    if micro_key(
        ui,
        to_rect(654.0, sw_y2, 68.0, sw_h),
        settings.record_source.short_label(),
        rec_src_active,
        Color32::from_rgb(255, 176, 0),
        scale,
        tr(lang, "Toggle recording input source (System audio loopback / Microphone)"),
    ) {
        actions.push(DeckUiAction::CycleRecordSource);
    }
    if micro_key(
        ui,
        to_rect(728.0, sw_y2, 64.0, sw_h),
        "TAPE",
        settings.tape_sound,
        Color32::from_rgb(83, 215, 105),
        scale,
        tr(lang, "Built-in analog tape DSP simulation (saturation, wow & flutter, hiss)"),
    ) {
        actions.push(DeckUiAction::ToggleTapeSound);
    }
    let type_label = format!("TYPE {}", settings.tape_type.short_label());
    if micro_key(
        ui,
        to_rect(798.0, sw_y2, 74.0, sw_h),
        &type_label,
        settings.tape_sound,
        Color32::from_rgb(120, 195, 255),
        scale,
        tr(lang, "Tape formulation: Type I (Normal) / Type II (Chrome) / Type IV (Metal)"),
    ) {
        actions.push(DeckUiAction::CycleTapeType);
    }
    if micro_key(
        ui,
        to_rect(878.0, sw_y2, 68.0, sw_h),
        "DOLBY",
        settings.tape_sound && settings.dolby_nr,
        Color32::from_rgb(255, 176, 0),
        scale,
        tr(lang, "Dolby NR: reduces high-frequency tape hiss (-10 dB above 1.5 kHz)"),
    ) {
        actions.push(DeckUiAction::ToggleDolbyNr);
    }

    // ── 4. Vertical Physical Volume Fader (Right) ───────────────────────────────
    let vol_rect = to_rect(958.0, 10.0, 60.0, 114.0);
    if let Some(new_vol) = paint_volume_fader(ui, vol_rect, settings.master_volume, scale, tr(lang, "Volume: drag fader or scroll mouse wheel")) {
        actions.push(DeckUiAction::SetVolume(new_vol));
    }

    // ── 5. Lower Mechanical Transport Key Bay (Pure Vector Icons) ───────────────
    let rec_tip = if write_protected {
        tr(lang, "Cassette is write-protected (disable read-only tab in Edit content)")
    } else {
        tr(lang, "Hold REC for 1s and release to start recording (click to stop)")
    };
    let keys: &[(TransportIcon, &str, bool, Color32, DeckUiAction, &str)] = &[
        (TransportIcon::Eject, "EJECT", false, Color32::from_rgb(220, 224, 232), DeckUiAction::Eject, tr(lang, "Eject cassette and return to shelf (Esc)")),
        (TransportIcon::Stop, "STOP", false, Color32::from_rgb(235, 145, 75), DeckUiAction::Stop, tr(lang, "Stop tape")),
        (TransportIcon::Rwnd, "RWND", status == TransportStatus::Rwnd, Color32::from_rgb(255, 190, 50), DeckUiAction::Rewind, tr(lang, "Rewind tape (Left Arrow)")),
        (TransportIcon::Play, "PLAY", status == TransportStatus::Play || recording, Color32::from_rgb(83, 215, 105), DeckUiAction::Play, tr(lang, "Play cassette (Space)")),
        (TransportIcon::Ffwd, "FFWD", status == TransportStatus::Ffwd, Color32::from_rgb(255, 190, 50), DeckUiAction::Ffwd, tr(lang, "Fast forward tape (Right Arrow)")),
        (TransportIcon::Pause, "PAUSE", paused, Color32::from_rgb(255, 176, 0), DeckUiAction::Pause, tr(lang, "Pause / resume playback")),
        (TransportIcon::Rec(rec_hold_progress), "REC", recording, Color32::from_rgb(245, 68, 72), DeckUiAction::ToggleRecord, rec_tip),
        (TransportIcon::Flip, "FLIP", false, Color32::from_rgb(120, 195, 255), DeckUiAction::Reverse, tr(lang, "Flip cassette to the other side (3D)")),
    ];

    let bay_x = 16.0;
    let bay_w = 1002.0;
    let gap = 8.0;
    let key_w = (bay_w - gap * (keys.len() as f32 - 1.0)) / keys.len() as f32;
    for (i, (icon, label, latched, led_col, act, tip)) in keys.iter().enumerate() {
        let kx = bay_x + i as f32 * (key_w + gap);
        let krect = to_rect(kx, 136.0, key_w, 48.0);
        if matches!(act, DeckUiAction::ToggleRecord) {
            if let Some(rec_act) = transport_key_rec_hold(
                ui,
                krect,
                recording,
                write_protected,
                &mut state.rec_hold_started,
                &mut state.rec_reject_at,
                &mut state.rec_reject_latched_down,
                *led_col,
                scale,
                tip,
            ) {
                actions.push(rec_act);
            }
        } else if transport_key(ui, krect, *icon, label, *latched, *led_col, scale, tip) {
            actions.push(act.clone());
        }
    }

    actions
}

fn paint_vu_meter(p: &egui::Painter, rect: Rect, ch: usize, needle_val: f32, peak: bool, scale: f32) {
    // Single clean dark recessed meter housing (no double inner rectangle or stray bands)
    p.rect_filled(rect, CornerRadius::same(4), Color32::from_rgb(17, 19, 24));
    p.rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.2_f32, Color32::from_rgb(76, 80, 88)), StrokeKind::Inside);

    let inner = rect.shrink(3.0 * scale);
    let clipped = p.with_clip_rect(inner);

    // High-positioned arc filling the full meter height cleanly with >= 8px left/right margins
    let pivot = Pos2::new(inner.center().x, inner.bottom() + 14.0 * scale);
    let radius = inner.height() * 0.86;
    let a_min = -34.0f32.to_radians();
    let a_max = 34.0f32.to_radians();
    let zero_vu_t = 0.76f32;

    let light_scale = Color32::from_rgb(224, 230, 240);
    let red_scale = Color32::from_rgb(245, 76, 76);

    // Scale arc (light silver-white below 0 VU, vivid red above 0 VU)
    let steps = 28;
    for i in 0..steps {
        let t0 = i as f32 / steps as f32;
        let t1 = (i + 1) as f32 / steps as f32;
        let a0 = a_min + (a_max - a_min) * t0;
        let a1 = a_min + (a_max - a_min) * t1;
        let pt0 = Pos2::new(pivot.x + radius * a0.sin(), pivot.y - radius * a0.cos());
        let pt1 = Pos2::new(pivot.x + radius * a1.sin(), pivot.y - radius * a1.cos());
        let col = if t0 >= zero_vu_t { red_scale } else { light_scale };
        let w = if t0 >= zero_vu_t { 2.4 * scale } else { 1.4 * scale };
        clipped.line_segment([pt0, pt1], Stroke::new(w, col));
    }

    // Major ticks & bright scale labels
    let ticks: &[(f32, &str, bool)] = &[
        (0.0, "-20", false),
        (0.26, "-10", false),
        (0.50, "-5", false),
        (0.64, "-3", false),
        (zero_vu_t, "0", false),
        (1.0, "+3", true),
    ];
    for &(t, lbl, red) in ticks {
        let a = a_min + (a_max - a_min) * t;
        let p_in = Pos2::new(pivot.x + (radius - 5.5 * scale) * a.sin(), pivot.y - (radius - 5.5 * scale) * a.cos());
        let p_out = Pos2::new(pivot.x + (radius + 3.5 * scale) * a.sin(), pivot.y - (radius + 3.5 * scale) * a.cos());
        let col = if red { red_scale } else { light_scale };
        clipped.line_segment([p_in, p_out], Stroke::new(1.3 * scale, col));
        let p_txt = Pos2::new(pivot.x + (radius + 11.5 * scale) * a.sin(), pivot.y - (radius + 11.5 * scale) * a.cos());
        clipped.text(p_txt, Align2::CENTER_CENTER, lbl, FontId::proportional(8.4 * scale), col);
    }

    // Channel label ("VU L" / "VU R") well centered inside the dial
    clipped.text(
        Pos2::new(inner.center().x, inner.bottom() - 32.0 * scale),
        Align2::CENTER_CENTER,
        if ch == 0 { "VU  L" } else { "VU  R" },
        FontId::proportional(11.5 * scale),
        Color32::from_rgb(214, 220, 232),
    );

    // Peak LED in top-right corner
    let led_pos = Pos2::new(inner.right() - 10.0 * scale, inner.top() + 10.0 * scale);
    let led_col = if peak {
        Color32::from_rgb(255, 62, 62)
    } else {
        Color32::from_rgb(56, 28, 30)
    };
    clipped.circle_filled(led_pos, 3.8 * scale, led_col);
    if peak {
        clipped.circle_filled(led_pos, 7.0 * scale, Color32::from_rgba_unmultiplied(255, 62, 62, 85));
    }

    // Luminous warm-amber needle emerging from bottom pivot cap
    let norm = (needle_val / 1.28).clamp(0.0, 1.0);
    let angle = a_min + (a_max - a_min) * norm;
    let tip = Pos2::new(pivot.x + (radius + 2.5 * scale) * angle.sin(), pivot.y - (radius + 2.5 * scale) * angle.cos());
    let base_pt = Pos2::new(pivot.x + (radius * 0.14) * angle.sin(), pivot.y - (radius * 0.14) * angle.cos());
    clipped.line_segment(
        [base_pt, tip],
        Stroke::new(4.0 * scale, Color32::from_rgba_unmultiplied(255, 176, 48, 42)),
    );
    clipped.line_segment(
        [base_pt, tip],
        Stroke::new(1.8 * scale, Color32::from_rgb(255, 194, 74)),
    );

    // Physical needle pivot cap resting cleanly on the bottom edge
    let cap_center = Pos2::new(inner.center().x, inner.bottom() + 2.0 * scale);
    clipped.circle_filled(cap_center, 11.0 * scale, Color32::from_rgb(32, 35, 42));
    clipped.circle_stroke(cap_center, 11.0 * scale, Stroke::new(1.0_f32, Color32::from_rgb(70, 74, 84)));
}

fn paint_volume_fader(ui: &mut Ui, rect: Rect, volume: u8, scale: f32, tip: &str) -> Option<u8> {
    let resp = ui.allocate_rect(rect, Sense::click_and_drag());
    let mut new_vol = None;
    let track_top = rect.top() + 26.0 * scale;
    let track_bot = rect.bottom() - 22.0 * scale;

    if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t = 1.0 - ((pos.y - track_top) / (track_bot - track_top).max(1.0)).clamp(0.0, 1.0);
            new_vol = Some((t * 100.0).round() as u8);
        }
    }

    let p = ui.painter().clone();
    p.rect_filled(rect, CornerRadius::same(4), Color32::from_rgb(20, 21, 24));
    p.rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.0_f32, Color32::from_rgb(66, 70, 78)), StrokeKind::Inside);

    p.text(
        Pos2::new(rect.center().x, rect.top() + 11.0 * scale),
        Align2::CENTER_CENTER,
        "VOL",
        FontId::proportional(9.5 * scale),
        Color32::from_rgb(166, 170, 178),
    );

    // Slot groove
    let slot = Rect::from_center_size(
        Pos2::new(rect.center().x, (track_top + track_bot) * 0.5),
        Vec2::new(5.0 * scale, track_bot - track_top),
    );
    p.rect_filled(slot, CornerRadius::same(2), Color32::from_rgb(8, 9, 11));

    // Scale ticks
    for i in 0..=5 {
        let ty = track_top + (i as f32 / 5.0) * (track_bot - track_top);
        p.line_segment(
            [Pos2::new(rect.left() + 8.0 * scale, ty), Pos2::new(rect.left() + 14.0 * scale, ty)],
            Stroke::new(1.0_f32, Color32::from_rgb(100, 105, 114)),
        );
        p.line_segment(
            [Pos2::new(rect.right() - 14.0 * scale, ty), Pos2::new(rect.right() - 8.0 * scale, ty)],
            Stroke::new(1.0_f32, Color32::from_rgb(100, 105, 114)),
        );
    }

    // Metallic fader knob
    let v = new_vol.unwrap_or(volume) as f32 / 100.0;
    let knob_y = track_bot - v * (track_bot - track_top);
    let knob = Rect::from_center_size(
        Pos2::new(rect.center().x, knob_y),
        Vec2::new(30.0 * scale, 11.5 * scale),
    );
    p.rect_filled(knob, CornerRadius::same(2), Color32::from_rgb(150, 156, 166));
    p.rect_stroke(knob, CornerRadius::same(2), Stroke::new(1.0_f32, Color32::from_rgb(42, 45, 52)), StrokeKind::Inside);
    p.line_segment(
        [Pos2::new(knob.left() + 4.0, knob.center().y), Pos2::new(knob.right() - 4.0, knob.center().y)],
        Stroke::new(1.5_f32, Color32::from_rgb(255, 180, 30)),
    );

    p.text(
        Pos2::new(rect.center().x, rect.bottom() - 8.0 * scale),
        Align2::CENTER_CENTER,
        format!("{}%", new_vol.unwrap_or(volume)),
        FontId::monospace(8.5 * scale),
        Color32::from_rgb(160, 165, 174),
    );

    resp.on_hover_text(tip);
    new_vol
}

fn micro_key(
    ui: &mut Ui,
    rect: Rect,
    label: &str,
    active: bool,
    led_col: Color32,
    scale: f32,
    tip: &str,
) -> bool {
    let resp = ui.allocate_rect(rect, Sense::click());
    let p = ui.painter().clone();
    let bg = if resp.is_pointer_button_down_on() {
        Color32::from_rgb(26, 28, 32)
    } else if resp.hovered() {
        Color32::from_rgb(66, 70, 78)
    } else if active {
        Color32::from_rgb(52, 56, 64)
    } else {
        Color32::from_rgb(46, 49, 56)
    };
    p.rect_filled(rect, CornerRadius::same(3), bg);
    p.rect_stroke(
        rect,
        CornerRadius::same(3),
        Stroke::new(1.0_f32, if active { led_col } else { Color32::from_rgb(24, 26, 30) }),
        StrokeKind::Inside,
    );
    // Tiny LED dot on left when active
    if active {
        p.circle_filled(Pos2::new(rect.left() + 6.0 * scale, rect.center().y), 2.5 * scale, led_col);
    }
    p.text(
        Pos2::new(rect.center().x + if active { 3.0 * scale } else { 0.0 }, rect.center().y),
        Align2::CENTER_CENTER,
        label,
        FontId::monospace(9.5 * scale),
        if active { Color32::WHITE } else { Color32::from_rgb(198, 202, 210) },
    );
    let clicked = resp.clicked();
    resp.on_hover_text(tip);
    clicked
}

#[derive(Debug, Clone, Copy)]
enum TransportIcon {
    Eject,
    Stop,
    Rwnd,
    Play,
    Ffwd,
    Pause,
    Rec(Option<f32>),
    Flip,
}

fn paint_transport_icon(p: &egui::Painter, center: Pos2, icon: TransportIcon, size: f32, col: Color32) {
    let h = size;
    let half = h * 0.5;
    match icon {
        TransportIcon::Eject => {
            // Upward triangle + bar underneath
            let tri = vec![
                Pos2::new(center.x, center.y - half),
                Pos2::new(center.x + half * 1.15, center.y + half * 0.25),
                Pos2::new(center.x - half * 1.15, center.y + half * 0.25),
            ];
            p.add(egui::Shape::convex_polygon(tri, col, Stroke::NONE));
            let bar = Rect::from_min_max(
                Pos2::new(center.x - half * 1.15, center.y + half * 0.55),
                Pos2::new(center.x + half * 1.15, center.y + half * 0.95),
            );
            p.rect_filled(bar, CornerRadius::same(1), col);
        }
        TransportIcon::Stop => {
            let sq = Rect::from_center_size(center, Vec2::splat(h * 0.88));
            p.rect_filled(sq, CornerRadius::same(1), col);
        }
        TransportIcon::Rwnd => {
            // Two crisp left-pointing triangles
            let tw = h * 0.72;
            for offset in [-tw * 0.52, tw * 0.52] {
                let cx = center.x + offset;
                let tri = vec![
                    Pos2::new(cx - tw * 0.5, center.y),
                    Pos2::new(cx + tw * 0.5, center.y - half * 0.92),
                    Pos2::new(cx + tw * 0.5, center.y + half * 0.92),
                ];
                p.add(egui::Shape::convex_polygon(tri, col, Stroke::NONE));
            }
        }
        TransportIcon::Play => {
            let tri = vec![
                Pos2::new(center.x - half * 0.8, center.y - half * 0.95),
                Pos2::new(center.x + half * 1.0, center.y),
                Pos2::new(center.x - half * 0.8, center.y + half * 0.95),
            ];
            p.add(egui::Shape::convex_polygon(tri, col, Stroke::NONE));
        }
        TransportIcon::Ffwd => {
            // Two crisp right-pointing triangles
            let tw = h * 0.72;
            for offset in [-tw * 0.52, tw * 0.52] {
                let cx = center.x + offset;
                let tri = vec![
                    Pos2::new(cx - tw * 0.5, center.y - half * 0.92),
                    Pos2::new(cx + tw * 0.5, center.y),
                    Pos2::new(cx - tw * 0.5, center.y + half * 0.92),
                ];
                p.add(egui::Shape::convex_polygon(tri, col, Stroke::NONE));
            }
        }
        TransportIcon::Pause => {
            // Two crisp vertical bars
            let bw = h * 0.28;
            let gap = h * 0.20;
            let left = Rect::from_center_size(
                Pos2::new(center.x - (bw * 0.5 + gap * 0.5), center.y),
                Vec2::new(bw, h * 0.92),
            );
            let right = Rect::from_center_size(
                Pos2::new(center.x + (bw * 0.5 + gap * 0.5), center.y),
                Vec2::new(bw, h * 0.92),
            );
            p.rect_filled(left, CornerRadius::same(1), col);
            p.rect_filled(right, CornerRadius::same(1), col);
        }
        TransportIcon::Rec(arm_progress) => {
            if let Some(progress) = arm_progress {
                // 3-second countdown red circle pie filling smoothly clockwise from 12 o'clock
                let r = half * 0.98;
                let track_bg = Color32::from_rgb(54, 24, 26);
                let fill_red = Color32::from_rgb(255, 68, 72);
                let ring_col = Color32::from_rgb(210, 68, 72);
                p.circle_filled(center, r, track_bg);

                let sweep = progress.clamp(0.0, 1.0) * TAU;
                if sweep > 0.01 {
                    let steps = ((sweep / TAU) * 32.0).ceil().max(1.0) as usize;
                    for i in 0..steps {
                        let a0 = -FRAC_PI_2 + sweep * (i as f32 / steps as f32);
                        let a1 = -FRAC_PI_2 + sweep * ((i + 1) as f32 / steps as f32);
                        let pt0 = Pos2::new(center.x + r * a0.cos(), center.y + r * a0.sin());
                        let pt1 = Pos2::new(center.x + r * a1.cos(), center.y + r * a1.sin());
                        p.add(egui::Shape::convex_polygon(
                            vec![center, pt0, pt1],
                            fill_red,
                            Stroke::NONE,
                        ));
                    }
                }
                p.circle_stroke(center, r, Stroke::new((size * 0.11).max(1.1_f32), ring_col));
                if progress >= 1.0 {
                    p.circle_filled(center, r * 1.45, Color32::from_rgba_unmultiplied(255, 68, 72, 85));
                }
            } else {
                // Iconic solid crimson record dot
                let red = if col == Color32::WHITE {
                    Color32::from_rgb(255, 76, 80)
                } else {
                    Color32::from_rgb(229, 64, 68)
                };
                if col == Color32::WHITE {
                    p.circle_filled(center, half * 1.45, Color32::from_rgba_unmultiplied(255, 68, 72, 75));
                }
                p.circle_filled(center, half * 0.92, red);
            }
        }
        TransportIcon::Flip => {
            // Top right-pointing arrow + bottom left-pointing arrow
            let stroke = Stroke::new((size * 0.14).max(1.5_f32), col);
            let y_top = center.y - half * 0.45;
            let y_bot = center.y + half * 0.45;
            let x_l = center.x - half * 1.05;
            let x_r = center.x + half * 1.05;
            let ah = half * 0.45;
            p.line_segment([Pos2::new(x_l, y_top), Pos2::new(x_r - ah * 0.4, y_top)], stroke);
            p.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(x_r, y_top),
                    Pos2::new(x_r - ah, y_top - ah * 0.72),
                    Pos2::new(x_r - ah, y_top + ah * 0.72),
                ],
                col,
                Stroke::NONE,
            ));
            p.line_segment([Pos2::new(x_l + ah * 0.4, y_bot), Pos2::new(x_r, y_bot)], stroke);
            p.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(x_l, y_bot),
                    Pos2::new(x_l + ah, y_bot - ah * 0.72),
                    Pos2::new(x_l + ah, y_bot + ah * 0.72),
                ],
                col,
                Stroke::NONE,
            ));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn transport_key_rec_hold(
    ui: &mut Ui,
    rect: Rect,
    recording: bool,
    write_protected: bool,
    hold_started: &mut Option<Instant>,
    reject_at: &mut Option<Instant>,
    reject_latched_down: &mut bool,
    led_col: Color32,
    scale: f32,
    tip: &str,
) -> Option<DeckUiAction> {
    let resp = ui.allocate_rect(rect, Sense::click_and_drag());
    let mut action: Option<DeckUiAction> = None;
    let mut progress: Option<f32> = None;

    let pointer_in = ui
        .ctx()
        .pointer_latest_pos()
        .is_some_and(|pos| rect.contains(pos));

    if recording {
        *hold_started = None;
        *reject_latched_down = false;
        if resp.clicked() {
            action = Some(DeckUiAction::ToggleRecord);
        }
    } else if write_protected {
        *hold_started = None;
        if resp.is_pointer_button_down_on() {
            if !*reject_latched_down {
                *reject_latched_down = true;
                *reject_at = Some(Instant::now());
                action = Some(DeckUiAction::RecordBlocked);
            }
            ui.ctx().request_repaint();
        } else {
            *reject_latched_down = false;
        }
    } else if resp.is_pointer_button_down_on() {
        *reject_latched_down = false;
        if pointer_in {
            let t0 = *hold_started.get_or_insert_with(Instant::now);
            let p = (t0.elapsed().as_secs_f32() / REC_HOLD_SECONDS).clamp(0.0, 1.0);
            progress = Some(p);
            ui.ctx().request_repaint();
        } else {
            // Dragging off REC aborts the hold cleanly
            *hold_started = None;
        }
    } else if let Some(t0) = hold_started.take() {
        let held_secs = t0.elapsed().as_secs_f32();
        let released_on_btn = pointer_in || resp.clicked() || resp.hovered();
        if held_secs >= REC_HOLD_SECONDS && released_on_btn {
            action = Some(DeckUiAction::ToggleRecord);
        }
    }

    // If write-protected, briefly dip the button (~110 ms) then automatically bounce it back up
    // even while the user's mouse is still pressed!
    let reject_bouncing = write_protected
        && reject_at.is_some_and(|t0| {
            let e = t0.elapsed().as_secs_f32();
            if e < 2.25 {
                ui.ctx().request_repaint();
            }
            e < 0.11
        });
    let down = if write_protected && !recording {
        reject_bouncing
    } else {
        recording || resp.is_pointer_button_down_on()
    };
    let p = ui.painter().clone();
    let key_rect = if down {
        rect.translate(Vec2::new(0.0, 2.0 * scale))
    } else {
        rect
    };

    p.rect_filled(rect.expand(1.5), CornerRadius::same(4), Color32::from_rgb(14, 15, 18));

    let fill = if down {
        Color32::from_rgb(44, 48, 56)
    } else if resp.hovered() {
        Color32::from_rgb(76, 80, 90)
    } else {
        Color32::from_rgb(60, 64, 72)
    };
    p.rect_filled(key_rect, CornerRadius::same(4), fill);
    p.rect_stroke(
        key_rect,
        CornerRadius::same(4),
        Stroke::new(
            1.2_f32,
            if down {
                Color32::from_rgb(30, 32, 36)
            } else {
                Color32::from_rgb(104, 110, 122)
            },
        ),
        StrokeKind::Inside,
    );

    let led_rect = Rect::from_center_size(
        Pos2::new(key_rect.center().x, key_rect.top() + 6.5 * scale),
        Vec2::new(28.0 * scale, 3.0 * scale),
    );
    let led_lit = recording || progress.is_some_and(|v| v >= 1.0);
    p.rect_filled(
        led_rect,
        CornerRadius::same(1),
        if led_lit {
            led_col
        } else if progress.is_some() || reject_bouncing {
            Color32::from_rgb(138, 42, 46)
        } else {
            Color32::from_rgb(28, 30, 34)
        },
    );

    let fg = if down { Color32::WHITE } else { Color32::from_rgb(224, 228, 236) };
    let icon_center = Pos2::new(key_rect.center().x - 21.0 * scale, key_rect.center().y + 4.5 * scale);
    paint_transport_icon(&p, icon_center, TransportIcon::Rec(progress), 11.0 * scale, fg);

    p.text(
        Pos2::new(key_rect.center().x + 11.0 * scale, key_rect.center().y + 4.5 * scale),
        Align2::CENTER_CENTER,
        "REC",
        FontId::proportional(11.0 * scale),
        fg,
    );

    resp.on_hover_text(tip);
    action
}

#[allow(clippy::too_many_arguments)]
fn transport_key(
    ui: &mut Ui,
    rect: Rect,
    icon: TransportIcon,
    label: &str,
    latched: bool,
    led_col: Color32,
    scale: f32,
    tip: &str,
) -> bool {
    let resp = ui.allocate_rect(rect, Sense::click());
    let down = latched || resp.is_pointer_button_down_on();
    let p = ui.painter().clone();

    let key_rect = if down {
        rect.translate(Vec2::new(0.0, 2.0 * scale))
    } else {
        rect
    };

    // Recessed housing shadow
    p.rect_filled(rect.expand(1.5), CornerRadius::same(4), Color32::from_rgb(14, 15, 18));

    let fill = if down {
        Color32::from_rgb(44, 48, 56)
    } else if resp.hovered() {
        Color32::from_rgb(76, 80, 90)
    } else {
        Color32::from_rgb(60, 64, 72)
    };
    p.rect_filled(key_rect, CornerRadius::same(4), fill);
    p.rect_stroke(
        key_rect,
        CornerRadius::same(4),
        Stroke::new(
            1.2_f32,
            if down {
                Color32::from_rgb(30, 32, 36)
            } else {
                Color32::from_rgb(104, 110, 122)
            },
        ),
        StrokeKind::Inside,
    );

    // Top LED indicator strip
    let led_rect = Rect::from_center_size(
        Pos2::new(key_rect.center().x, key_rect.top() + 6.5 * scale),
        Vec2::new(28.0 * scale, 3.0 * scale),
    );
    p.rect_filled(
        led_rect,
        CornerRadius::same(1),
        if down { led_col } else { Color32::from_rgb(28, 30, 34) },
    );

    let fg = if down { Color32::WHITE } else { Color32::from_rgb(224, 228, 236) };
    let icon_center = Pos2::new(key_rect.center().x - 21.0 * scale, key_rect.center().y + 4.5 * scale);
    paint_transport_icon(&p, icon_center, icon, 11.0 * scale, fg);

    p.text(
        Pos2::new(key_rect.center().x + 11.0 * scale, key_rect.center().y + 4.5 * scale),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(11.0 * scale),
        fg,
    );

    let clicked = resp.clicked();
    resp.on_hover_text(tip);
    clicked
}

fn format_mmss(secs: f64) -> String {
    let s = secs.max(0.0).floor() as u64;
    format!("{:02}:{:02}", s / 60, s % 60)
}

fn truncate_display(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

#[allow(dead_code)]
fn _pi_ref() -> f32 {
    PI
}
