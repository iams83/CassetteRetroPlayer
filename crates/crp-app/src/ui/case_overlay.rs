use crp_core::model::{Cassette, Side, Track};
use egui::{Align2, Color32, CornerRadius, FontId, Frame, Pos2, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2};

pub enum CaseOverlayAction {
    Close,
    JumpToTrack { side: Side, track_index: usize },
}

/// Renders the opened cassette jewel-case J-card inlay showing Side A & Side B tracklists
/// beside the live 3D cassette (so the spinning tape remains visible).
pub fn show_case_overlay(ui: &mut Ui, cassette: &Cassette) -> Option<CaseOverlayAction> {
    let mut action = None;

    Frame::new()
        .fill(Color32::from_rgba_unmultiplied(245, 239, 224, 252))
        .stroke(Stroke::new(1.5_f32, Color32::from_rgb(76, 70, 58)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(14.0)
        .show(ui, |ui| {
            ui.set_height((ui.available_height()).max(160.0));

            // Header bar
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{}  (C-{})",
                        cassette.display_name(),
                        cassette.tape_length_minutes()
                    ))
                    .strong()
                    .size(16.0)
                    .color(Color32::from_rgb(28, 25, 20)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let close_btn = egui::Button::new(
                        RichText::new("X Close (I)")
                            .size(11.5)
                            .color(Color32::from_rgb(245, 240, 230)),
                    )
                    .fill(Color32::from_rgb(64, 60, 54))
                    .corner_radius(CornerRadius::same(4));
                    if ui.add(close_btn).clicked() {
                        action = Some(CaseOverlayAction::Close);
                    }
                });
            });

            ui.add_space(4.0);
            let sep_rect = ui.allocate_exact_size(Vec2::new(ui.available_width(), 2.0), Sense::hover()).0;
            ui.painter().rect_filled(sep_rect, CornerRadius::ZERO, Color32::from_rgb(192, 180, 156));
            ui.add_space(6.0);

            ScrollArea::vertical()
                .id_salt("case_jcard_tracks_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for (side_idx, side_id) in Side::BOTH.iter().enumerate() {
                        if side_idx > 0 {
                            ui.add_space(10.0);
                            let div = ui
                                .allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover())
                                .0;
                            ui.painter().rect_filled(div, CornerRadius::ZERO, Color32::from_rgb(212, 202, 180));
                            ui.add_space(8.0);
                        }

                        let side = cassette.side(*side_id);
                        let is_current_side = cassette.current_side == *side_id;
                        let cur_track_idx = side.current_track().map(|(i, _, _)| i);
                        let dur = side.audio_duration_seconds().round() as u64;

                        // Side section header
                        ui.horizontal(|ui| {
                            let badge_bg = if is_current_side {
                                Color32::from_rgb(186, 60, 28)
                            } else {
                                Color32::from_rgb(84, 78, 68)
                            };
                            let (badge_rect, _) = ui.allocate_exact_size(Vec2::new(50.0, 20.0), Sense::hover());
                            ui.painter().rect_filled(badge_rect, CornerRadius::same(3), badge_bg);
                            ui.painter().text(
                                badge_rect.center(),
                                Align2::CENTER_CENTER,
                                format!("SIDE {}", side_id.as_str()),
                                FontId::monospace(10.5),
                                Color32::from_rgb(252, 248, 240),
                            );

                            let side_title = if side.header_line.trim().is_empty() {
                                format!("({:02}:{:02})", dur / 60, dur % 60)
                            } else {
                                format!("{}  ({:02}:{:02})", side.header_line.trim(), dur / 60, dur % 60)
                            };
                            ui.label(
                                RichText::new(side_title)
                                    .strong()
                                    .size(13.0)
                                    .color(if is_current_side {
                                        Color32::from_rgb(164, 48, 20)
                                    } else {
                                        Color32::from_rgb(56, 52, 46)
                                    }),
                            );
                        });
                        ui.add_space(5.0);

                        let mut num = 1usize;
                        for (t_idx, track) in side.tracks.iter().enumerate() {
                            if let Track::Audio(meta) = track {
                                let secs = meta.track_length.round() as u64;
                                let missing = meta.is_missing();
                                let active = is_current_side && cur_track_idx == Some(t_idx);

                                let title_str = if meta.artist.is_empty() {
                                    format!(
                                        "{:02}. {}{}",
                                        num,
                                        meta.display_title(),
                                        if missing { " (missing)" } else { "" }
                                    )
                                } else {
                                    format!(
                                        "{:02}. {} — {}{}",
                                        num,
                                        meta.artist,
                                        meta.display_title(),
                                        if missing { " (missing)" } else { "" }
                                    )
                                };
                                let dur_str = format!("{:02}:{:02}", secs / 60, secs % 60);

                                let row_w = ui.available_width();
                                let row_h = 25.0;
                                let (row_rect, resp) = ui.allocate_exact_size(Vec2::new(row_w, row_h), Sense::click());
                                let p = ui.painter();

                                // Distinct warm terracotta highlight for selected track, subtle parchment tint on hover
                                if active {
                                    let bg = if resp.hovered() {
                                        Color32::from_rgb(198, 68, 32)
                                    } else {
                                        Color32::from_rgb(184, 58, 26)
                                    };
                                    p.rect_filled(row_rect, CornerRadius::same(4), bg);
                                    p.rect_stroke(
                                        row_rect,
                                        CornerRadius::same(4),
                                        Stroke::new(1.0_f32, Color32::from_rgb(142, 40, 16)),
                                        StrokeKind::Inside,
                                    );
                                } else if resp.hovered() {
                                    p.rect_filled(
                                        row_rect,
                                        CornerRadius::same(4),
                                        Color32::from_rgb(230, 220, 198),
                                    );
                                } else if num % 2 == 0 {
                                    p.rect_filled(
                                        row_rect,
                                        CornerRadius::same(3),
                                        Color32::from_rgba_unmultiplied(195, 182, 155, 42),
                                    );
                                }

                                let fg = if active {
                                    Color32::from_rgb(255, 251, 242)
                                } else if missing {
                                    Color32::from_rgb(168, 62, 62)
                                } else {
                                    Color32::from_rgb(30, 28, 24)
                                };
                                let dur_fg = if active {
                                    Color32::from_rgb(255, 228, 196)
                                } else {
                                    Color32::from_rgb(104, 96, 82)
                                };

                                // Small crisp vector play arrow on the currently selected track
                                let text_left = if active {
                                    let tri_cx = row_rect.left() + 11.0;
                                    let tri_cy = row_rect.center().y;
                                    p.add(egui::Shape::convex_polygon(
                                        vec![
                                            Pos2::new(tri_cx - 3.5, tri_cy - 4.5),
                                            Pos2::new(tri_cx + 4.5, tri_cy),
                                            Pos2::new(tri_cx - 3.5, tri_cy + 4.5),
                                        ],
                                        Color32::from_rgb(255, 232, 168),
                                        Stroke::NONE,
                                    ));
                                    row_rect.left() + 22.0
                                } else {
                                    row_rect.left() + 8.0
                                };

                                // Duration right-aligned
                                let dur_right = row_rect.right() - 8.0;
                                p.text(
                                    Pos2::new(dur_right, row_rect.center().y),
                                    Align2::RIGHT_CENTER,
                                    &dur_str,
                                    FontId::monospace(11.5),
                                    dur_fg,
                                );

                                // Track label clipped cleanly before duration
                                let clip = egui::Rect::from_min_max(
                                    Pos2::new(text_left, row_rect.top()),
                                    Pos2::new((dur_right - 46.0).max(text_left + 20.0), row_rect.bottom()),
                                );
                                p.with_clip_rect(clip).text(
                                    Pos2::new(text_left, row_rect.center().y),
                                    Align2::LEFT_CENTER,
                                    &title_str,
                                    FontId::proportional(if active { 13.0 } else { 12.5 }),
                                    fg,
                                );

                                if resp.clicked() {
                                    action = Some(CaseOverlayAction::JumpToTrack {
                                        side: *side_id,
                                        track_index: t_idx,
                                    });
                                }
                                num += 1;
                            }
                        }

                        if num == 1 {
                            ui.label(
                                RichText::new("  — Empty side —")
                                    .italics()
                                    .size(12.0)
                                    .color(Color32::from_rgb(120, 112, 98)),
                            );
                        }
                    }
                });
        });

    action
}
