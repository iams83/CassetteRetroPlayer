use crp_audio::LevelMeter;
use crp_core::model::{Cassette, DeckSettings, Side, Track, TransportStatus};
use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use std::f32::consts::PI;
use std::time::Instant;

const REF_W: f32 = 1034.0;
const REF_H: f32 = 196.0;
const ZERO_VU_DB: f64 = -11.0;
const NEEDLE_SECONDS: f64 = 0.075;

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
    ToggleMicSource,
    SetVolume(u8),
}

pub struct DeckPanelState {
    needle: [f64; 2],
    peak_until: [Option<Instant>; 2],
    last_tick: Instant,
    pub counter_zero: f64,
    pub counter_side: Option<(usize, Side)>,
}

impl Default for DeckPanelState {
    fn default() -> Self {
        Self {
            needle: [0.0, 0.0],
            peak_until: [None, None],
            last_tick: Instant::now(),
            counter_zero: 0.0,
            counter_side: None,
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
) -> Vec<DeckUiAction> {
    let mut actions = Vec::new();
    let avail_w = ui.available_width().max(480.0);
    let scale = (avail_w / REF_W).clamp(0.55, 1.35);
    let panel_w = REF_W * scale;
    let panel_h = REF_H * scale;

    let (outer_rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, panel_h + 6.0), Sense::hover());
    let origin = Pos2::new(
        outer_rect.center().x - panel_w * 0.5,
        outer_rect.top() + 3.0,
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

    // 3-digit rolling mechanical drum counter (physical wheels that roll up & down)
    let drum_rect = to_rect(24.0, 28.0, 96.0, 38.0);
    p.rect_filled(drum_rect, CornerRadius::same(4), Color32::from_rgb(10, 11, 13));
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

        // Cylindrical ivory drum shading (darker top/bottom, bright center)
        let slices = 8;
        for s in 0..slices {
            let t0 = s as f32 / slices as f32;
            let t1 = (s + 1) as f32 / slices as f32;
            let tm = (t0 + t1) * 0.5;
            // Cosine profile for cylinder curvature
            let light = 0.58 + 0.42 * (tm * PI).sin();
            let r = (247.0 * light) as u8;
            let g = (242.0 * light) as u8;
            let b = (226.0 * light) as u8;
            let sr = Rect::from_min_max(
                Pos2::new(wheel_rect.left(), wheel_rect.top() + t0 * wheel_h),
                Pos2::new(wheel_rect.right(), wheel_rect.top() + t1 * wheel_h + 0.5),
            );
            p.rect_filled(sr, CornerRadius::ZERO, Color32::from_rgb(r, g, b));
        }

        // Clipped rolling digits: current moves UP as counter increases, next rises from bottom
        let clipped = p.with_clip_rect(wheel_rect);
        let d_cur = digits[i];
        let d_next = (d_cur + 1) % 10;
        let d_prev = (d_cur + 9) % 10;
        let r_frac = rolls[i];
        let digit_col = if i == 2 {
            Color32::from_rgb(179, 32, 37) // Classic vintage red units wheel
        } else {
            Color32::from_rgb(24, 24, 26)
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

        // Top & bottom curved drum shadows inside slot
        let top_sh = Rect::from_min_size(wheel_rect.min, Vec2::new(wheel_w, wheel_h * 0.24));
        let bot_sh = Rect::from_min_size(
            Pos2::new(wheel_rect.left(), wheel_rect.bottom() - wheel_h * 0.24),
            Vec2::new(wheel_w, wheel_h * 0.24),
        );
        p.rect_filled(top_sh, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(0, 0, 0, 72));
        p.rect_filled(bot_sh, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(0, 0, 0, 82));
        p.rect_stroke(wheel_rect, CornerRadius::ZERO, Stroke::new(0.8_f32, Color32::from_rgb(30, 30, 34)), StrokeKind::Inside);
    }

    if micro_key(ui, to_rect(126.0, 29.0, 58.0, 17.0), "RESET", false, Color32::from_rgb(180, 184, 192), scale, "Reset tape counter to 000 (Key 0)") {
        actions.push(DeckUiAction::ResetCounter);
    }
    if micro_key(ui, to_rect(126.0, 49.0, 58.0, 17.0), "MEM", settings.memory_stop, Color32::from_rgb(255, 176, 0), scale, "Memory stop: rewind stops at 000") {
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
    let time_rect = to_rect(26.0, 72.0, 158.0, 42.0);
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

    let (line1, line2, badge) = if recording {
        (
            "RECORDING IN PROGRESS".to_string(),
            "Press REC or STOP to finish take".to_string(),
            "REC".to_string(),
        )
    } else if let Some(c) = cassette {
        let side = c.current_side_ref();
        let side_tag = format!("SIDE {}", c.current_side.as_str());
        let (t1, t2) = match side.current_track() {
            Some((_, Track::Audio(m), _)) => {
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
                (title, sub)
            }
            Some((_, Track::Blank { .. }, _)) => ("— Blank Tape —".to_string(), c.display_name().to_string()),
            None => (c.display_name().to_string(), "Empty side".to_string()),
        };
        (t1, t2, side_tag)
    } else {
        (
            "NO CASSETTE LOADED".to_string(),
            "Select a cassette from the shelf or drop audio files".to_string(),
            "IDLE".to_string(),
        )
    };

    // Side/status badge
    let badge_rect = Rect::from_min_size(
        Pos2::new(disp_rect.left() + 8.0 * scale, disp_rect.top() + 8.0 * scale),
        Vec2::new(56.0 * scale, 18.0 * scale),
    );
    let badge_col = if recording {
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

    let text_x = disp_rect.left() + 74.0 * scale;
    p.text(
        Pos2::new(text_x, disp_rect.top() + 17.0 * scale),
        Align2::LEFT_CENTER,
        truncate_display(&line1, 38),
        FontId::proportional(14.0 * scale),
        if recording { Color32::from_rgb(255, 110, 110) } else { Color32::from_rgb(255, 198, 92) },
    );
    p.text(
        Pos2::new(text_x, disp_rect.top() + 39.0 * scale),
        Align2::LEFT_CENTER,
        truncate_display(&line2, 46),
        FontId::proportional(11.5 * scale),
        Color32::from_rgb(160, 172, 184),
    );

    // Tactical switches row below track display
    let sw_y = 74.0;
    let sw_h = 22.0;
    let sw_y2 = 100.0;

    let ar_label = format!("REV:{}", settings.auto_reverse.short_label());
    if micro_key(
        ui,
        to_rect(534.0, sw_y, 76.0, sw_h),
        &ar_label,
        settings.auto_reverse != crp_core::model::AutoReverse::Off,
        Color32::from_rgb(83, 215, 105),
        scale,
        "Auto Reverse mode: OFF / ONCE / LOOP",
    ) {
        actions.push(DeckUiAction::CycleAutoReverse);
    }
    if micro_key(ui, to_rect(616.0, sw_y, 52.0, sw_h), "|<<", false, Color32::from_rgb(190, 196, 204), scale, "Track Search Back (Page Up)") {
        actions.push(DeckUiAction::TrackSearch(-1));
    }
    if micro_key(ui, to_rect(674.0, sw_y, 52.0, sw_h), ">>|", false, Color32::from_rgb(190, 196, 204), scale, "Track Search Forward (Page Down)") {
        actions.push(DeckUiAction::TrackSearch(1));
    }
    if micro_key(ui, to_rect(734.0, sw_y, 64.0, sw_h), "LIST", case_shown, Color32::from_rgb(255, 176, 0), scale, "Open/close cassette case inlay tracklist (Key I)") {
        actions.push(DeckUiAction::ToggleCase);
    }
    if micro_key(ui, to_rect(804.0, sw_y, 66.0, sw_h), "FIND", false, Color32::from_rgb(120, 195, 255), scale, "Search tracks across all cassettes (Ctrl+F)") {
        actions.push(DeckUiAction::OpenSearch);
    }
    if micro_key_rec(ui, to_rect(876.0, sw_y, 70.0, sw_h), recording, scale, "Start / stop audio recording onto this side (Key R)") {
        actions.push(DeckUiAction::ToggleRecord);
    }

    // Second row of tactical switches
    if micro_key(ui, to_rect(534.0, sw_y2, 76.0, sw_h), "SND", settings.mechanic_sounds, Color32::from_rgb(255, 176, 0), scale, "Toggle synthesized mechanism & button noises") {
        actions.push(DeckUiAction::ToggleSounds);
    }
    let lvl_tip = if loudness_pending > 0 {
        format!("EBU R 128 loudness levelling (measuring {loudness_pending} tracks in background)")
    } else {
        "EBU R 128 loudness levelling: keeps all tracks at balanced loudness".to_string()
    };
    if micro_key(ui, to_rect(616.0, sw_y2, 78.0, sw_h), "LVL R128", settings.levelling, Color32::from_rgb(83, 215, 105), scale, &lvl_tip) {
        actions.push(DeckUiAction::ToggleLevelling);
    }
    let mic_label = if settings.record_microphone { "IN:MIC" } else { "IN:SYS" };
    if micro_key(ui, to_rect(700.0, sw_y2, 74.0, sw_h), mic_label, settings.record_microphone, Color32::from_rgb(255, 176, 0), scale, "Toggle recording input source") {
        actions.push(DeckUiAction::ToggleMicSource);
    }

    // Subtle status pill on right of row 2
    let info_rect = to_rect(782.0, sw_y2, 164.0, sw_h);
    let info_text = if loudness_pending > 0 {
        format!("R128 scan: {loudness_pending} left")
    } else {
        "HI-FI STEREO  •  GPU".to_string()
    };
    p.text(
        info_rect.center(),
        Align2::CENTER_CENTER,
        &info_text,
        FontId::monospace(9.5 * scale),
        Color32::from_rgb(130, 136, 148),
    );

    // ── 4. Vertical Physical Volume Fader (Right) ───────────────────────────────
    let vol_rect = to_rect(958.0, 10.0, 60.0, 114.0);
    if let Some(new_vol) = paint_volume_fader(ui, vol_rect, settings.master_volume, scale) {
        actions.push(DeckUiAction::SetVolume(new_vol));
    }

    // ── 5. Lower Mechanical Transport Key Bay (Pure Vector Icons) ───────────────
    let keys: &[(TransportIcon, &str, bool, Color32, DeckUiAction, &str)] = &[
        (TransportIcon::Eject, "EJECT", false, Color32::from_rgb(220, 224, 232), DeckUiAction::Eject, "Eject cassette and return to shelf (Esc)"),
        (TransportIcon::Stop, "STOP", status == TransportStatus::Stop, Color32::from_rgb(235, 145, 75), DeckUiAction::Stop, "Stop tape"),
        (TransportIcon::Rwnd, "RWND", status == TransportStatus::Rwnd, Color32::from_rgb(255, 190, 50), DeckUiAction::Rewind, "Rewind tape (Left Arrow)"),
        (TransportIcon::Play, "PLAY", status == TransportStatus::Play && !paused, Color32::from_rgb(83, 215, 105), DeckUiAction::Play, "Play cassette (Space)"),
        (TransportIcon::Ffwd, "FFWD", status == TransportStatus::Ffwd, Color32::from_rgb(255, 190, 50), DeckUiAction::Ffwd, "Fast forward tape (Right Arrow)"),
        (TransportIcon::Pause, "PAUSE", paused, Color32::from_rgb(255, 176, 0), DeckUiAction::Pause, "Pause / resume playback"),
        (TransportIcon::Flip, "FLIP", false, Color32::from_rgb(120, 195, 255), DeckUiAction::Reverse, "Flip cassette to the other side (3D)"),
    ];

    let bay_x = 16.0;
    let bay_w = 1002.0;
    let gap = 8.0;
    let key_w = (bay_w - gap * (keys.len() as f32 - 1.0)) / keys.len() as f32;
    for (i, (icon, label, latched, led_col, act, tip)) in keys.iter().enumerate() {
        let kx = bay_x + i as f32 * (key_w + gap);
        let krect = to_rect(kx, 136.0, key_w, 48.0);
        if transport_key(ui, krect, *icon, label, *latched, *led_col, scale, tip) {
            actions.push(act.clone());
        }
    }

    actions
}

fn paint_vu_meter(p: &egui::Painter, rect: Rect, ch: usize, needle_val: f32, peak: bool, scale: f32) {
    // Bezel
    p.rect_filled(rect, CornerRadius::same(4), Color32::from_rgb(18, 19, 22));
    p.rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.2_f32, Color32::from_rgb(76, 80, 88)), StrokeKind::Inside);

    // Warm backlit cream/amber meter face
    let face = rect.shrink(6.0 * scale);
    p.rect_filled(face, CornerRadius::same(3), Color32::from_rgb(240, 228, 190));
    // Subtle lower warmth gradient simulation
    let lower_face = Rect::from_min_max(
        Pos2::new(face.left(), face.center().y),
        face.max,
    );
    p.rect_filled(lower_face, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(212, 182, 118, 80));

    let pivot = Pos2::new(face.center().x, face.bottom() + 26.0 * scale);
    let radius = face.height() * 0.98;
    // Arc from -42 deg (left, -20 VU) to +42 deg (right, +3 VU)
    let a_min = -42.0f32.to_radians();
    let a_max = 42.0f32.to_radians();
    let zero_vu_t = 0.76f32;

    // Draw scale arc segments (black below 0 VU, red above 0 VU)
    let steps = 28;
    for i in 0..steps {
        let t0 = i as f32 / steps as f32;
        let t1 = (i + 1) as f32 / steps as f32;
        let a0 = a_min + (a_max - a_min) * t0;
        let a1 = a_min + (a_max - a_min) * t1;
        let pt0 = Pos2::new(pivot.x + radius * a0.sin(), pivot.y - radius * a0.cos());
        let pt1 = Pos2::new(pivot.x + radius * a1.sin(), pivot.y - radius * a1.cos());
        let col = if t0 >= zero_vu_t {
            Color32::from_rgb(205, 42, 42)
        } else {
            Color32::from_rgb(32, 30, 26)
        };
        let w = if t0 >= zero_vu_t { 2.4 * scale } else { 1.4 * scale };
        p.line_segment([pt0, pt1], Stroke::new(w, col));
    }

    // Major ticks & labels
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
        let p_in = Pos2::new(pivot.x + (radius - 6.0 * scale) * a.sin(), pivot.y - (radius - 6.0 * scale) * a.cos());
        let p_out = Pos2::new(pivot.x + (radius + 4.0 * scale) * a.sin(), pivot.y - (radius + 4.0 * scale) * a.cos());
        let col = if red { Color32::from_rgb(205, 42, 42) } else { Color32::from_rgb(32, 30, 26) };
        p.line_segment([p_in, p_out], Stroke::new(1.3 * scale, col));
        let p_txt = Pos2::new(pivot.x + (radius + 14.0 * scale) * a.sin(), pivot.y - (radius + 14.0 * scale) * a.cos());
        p.text(p_txt, Align2::CENTER_CENTER, lbl, FontId::proportional(8.5 * scale), col);
    }

    // Channel label ("VU L" / "VU R")
    p.text(
        Pos2::new(face.center().x, face.center().y + 12.0 * scale),
        Align2::CENTER_CENTER,
        if ch == 0 { "VU  L" } else { "VU  R" },
        FontId::proportional(11.0 * scale),
        Color32::from_rgb(65, 58, 44),
    );

    // Peak LED in upper right corner
    let led_pos = Pos2::new(face.right() - 12.0 * scale, face.top() + 11.0 * scale);
    let led_col = if peak {
        Color32::from_rgb(245, 55, 55)
    } else {
        Color32::from_rgb(82, 46, 44)
    };
    p.circle_filled(led_pos, 4.0 * scale, led_col);
    if peak {
        p.circle_filled(led_pos, 7.5 * scale, Color32::from_rgba_unmultiplied(255, 60, 60, 70));
    }

    // Needle clipped inside face
    let norm = (needle_val / 1.28).clamp(0.0, 1.0);
    let angle = a_min + (a_max - a_min) * norm;
    let tip = Pos2::new(pivot.x + (radius + 3.0 * scale) * angle.sin(), pivot.y - (radius + 3.0 * scale) * angle.cos());
    let base_pt = Pos2::new(pivot.x + (radius * 0.28) * angle.sin(), pivot.y - (radius * 0.28) * angle.cos());
    // Soft shadow
    let sh_off = Vec2::new(2.0 * scale, 2.0 * scale);
    let clipped = p.with_clip_rect(face);
    clipped.line_segment([base_pt + sh_off, tip + sh_off], Stroke::new(2.2 * scale, Color32::from_rgba_unmultiplied(0, 0, 0, 55)));
    clipped.line_segment([base_pt, tip], Stroke::new(1.8 * scale, Color32::from_rgb(28, 22, 18)));

    // Specular glass highlight band across top of VU meter
    let sheen = Rect::from_min_max(
        face.min,
        Pos2::new(face.right(), face.top() + face.height() * 0.24),
    );
    p.rect_filled(sheen, CornerRadius::same(2), Color32::from_rgba_unmultiplied(255, 255, 255, 32));
}

fn paint_volume_fader(ui: &mut Ui, rect: Rect, volume: u8, scale: f32) -> Option<u8> {
    let resp = ui.allocate_rect(rect, Sense::click_and_drag());
    let mut new_vol = None;
    let track_top = rect.top() + 24.0 * scale;
    let track_bot = rect.bottom() - 18.0 * scale;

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
        Vec2::new(30.0 * scale, 13.0 * scale),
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

    resp.on_hover_text("Volume: drag fader or scroll mouse wheel");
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
    Flip,
}

fn micro_key_rec(ui: &mut Ui, rect: Rect, recording: bool, scale: f32, tip: &str) -> bool {
    let resp = ui.allocate_rect(rect, Sense::click());
    let p = ui.painter().clone();
    let red = Color32::from_rgb(229, 72, 77);
    let bg = if resp.is_pointer_button_down_on() {
        Color32::from_rgb(26, 28, 32)
    } else if resp.hovered() {
        Color32::from_rgb(66, 70, 78)
    } else if recording {
        Color32::from_rgb(64, 34, 38)
    } else {
        Color32::from_rgb(46, 49, 56)
    };
    p.rect_filled(rect, CornerRadius::same(3), bg);
    p.rect_stroke(
        rect,
        CornerRadius::same(3),
        Stroke::new(1.0_f32, if recording { red } else { Color32::from_rgb(24, 26, 30) }),
        StrokeKind::Inside,
    );
    let dot_pos = Pos2::new(rect.center().x - 15.0 * scale, rect.center().y);
    p.circle_filled(dot_pos, 4.0 * scale, if recording { Color32::from_rgb(255, 68, 72) } else { red });
    if recording {
        p.circle_filled(dot_pos, 7.0 * scale, Color32::from_rgba_unmultiplied(255, 68, 72, 70));
    }
    p.text(
        Pos2::new(rect.center().x + 6.0 * scale, rect.center().y),
        Align2::CENTER_CENTER,
        "REC",
        FontId::monospace(9.5 * scale),
        if recording { Color32::WHITE } else { Color32::from_rgb(218, 222, 230) },
    );
    let clicked = resp.clicked();
    resp.on_hover_text(tip);
    clicked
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
        if latched { led_col } else { Color32::from_rgb(28, 30, 34) },
    );

    let fg = if latched { Color32::WHITE } else { Color32::from_rgb(224, 228, 236) };
    let icon_center = Pos2::new(key_rect.center().x - 24.0 * scale, key_rect.center().y + 4.5 * scale);
    paint_transport_icon(&p, icon_center, icon, 11.5 * scale, fg);

    p.text(
        Pos2::new(key_rect.center().x + 12.0 * scale, key_rect.center().y + 4.5 * scale),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(11.5 * scale),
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
