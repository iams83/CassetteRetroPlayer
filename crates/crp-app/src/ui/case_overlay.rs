use crp_core::model::{Cassette, Side, Track};
use egui::{Color32, CornerRadius, Frame, RichText, ScrollArea, Stroke, Ui};

pub enum CaseOverlayAction {
    Close,
    JumpToTrack { side: Side, track_index: usize },
}

/// Renders the opened cassette jewel-case inlay card showing the full tracklist of Side A & Side B.
pub fn show_case_overlay(ui: &mut Ui, cassette: &Cassette) -> Option<CaseOverlayAction> {
    let mut action = None;

    Frame::new()
        .fill(Color32::from_rgba_unmultiplied(244, 238, 222, 246))
        .stroke(Stroke::new(2.0_f32, Color32::from_rgb(60, 56, 48)))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(16.0)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{}  (C-{})", cassette.display_name(), cassette.tape_length_minutes()))
                        .strong()
                        .size(18.0)
                        .color(Color32::from_rgb(28, 26, 22)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("X Close (I)").clicked() {
                        action = Some(CaseOverlayAction::Close);
                    }
                });
            });
            ui.separator();

            let avail_h = (ui.available_height() - 8.0).max(160.0);
            ui.columns(2, |cols| {
                for (col_idx, side_id) in Side::BOTH.iter().enumerate() {
                    let side = cassette.side(*side_id);
                    let is_current_side = cassette.current_side == *side_id;
                    let cur_track_idx = side.current_track().map(|(i, _, _)| i);

                    cols[col_idx].vertical(|ui| {
                        let dur = side.audio_duration_seconds().round() as u64;
                        ui.label(
                            RichText::new(format!(
                                "SIDE {}  —  {}  ({:02}:{:02})",
                                side_id.as_str(),
                                side.header_line,
                                dur / 60,
                                dur % 60
                            ))
                            .strong()
                            .size(14.0)
                            .color(if is_current_side {
                                Color32::from_rgb(175, 52, 26)
                            } else {
                                Color32::from_rgb(42, 40, 36)
                            }),
                        );
                        ui.add_space(4.0);

                        ScrollArea::vertical()
                            .id_salt(("case_side", col_idx))
                            .max_height(avail_h - 36.0)
                            .show(ui, |ui| {
                                let mut num = 1usize;
                                for (t_idx, track) in side.tracks.iter().enumerate() {
                                    if let Track::Audio(meta) = track {
                                        let secs = meta.track_length.round() as u64;
                                        let missing = meta.is_missing();
                                        let active = is_current_side && cur_track_idx == Some(t_idx);
                                        let label = if meta.artist.is_empty() {
                                            format!(
                                                "{:02}. {}  [{:02}:{:02}]{}",
                                                num,
                                                meta.display_title(),
                                                secs / 60,
                                                secs % 60,
                                                if missing { " (missing)" } else { "" }
                                            )
                                        } else {
                                            format!(
                                                "{:02}. {} - {}  [{:02}:{:02}]{}",
                                                num,
                                                meta.artist,
                                                meta.display_title(),
                                                secs / 60,
                                                secs % 60,
                                                if missing { " (missing)" } else { "" }
                                            )
                                        };
                                        let text_col = if missing {
                                            Color32::from_rgb(160, 75, 75)
                                        } else if active {
                                            Color32::from_rgb(180, 48, 22)
                                        } else {
                                            Color32::from_rgb(32, 30, 26)
                                        };
                                        let rt = if active {
                                            RichText::new(format!("> {label}")).strong().color(text_col)
                                        } else {
                                            RichText::new(label).color(text_col)
                                        };
                                        if ui.selectable_label(active, rt).clicked() {
                                            action = Some(CaseOverlayAction::JumpToTrack {
                                                side: *side_id,
                                                track_index: t_idx,
                                            });
                                        }
                                        num += 1;
                                    }
                                }
                            });
                    });
                }
            });
        });

    action
}
