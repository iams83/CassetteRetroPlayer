use crp_core::i18n::{Language, tr};
use crp_core::model::{Cassette, Side, Track};
use egui::{
    Color32, CornerRadius, Frame, Margin, Pos2, RichText, ScrollArea, Sense, Stroke, StrokeKind,
    TextEdit, Ui, Vec2,
};
use std::path::PathBuf;

pub enum ContentEditorAction {
    Changed,
    AddFilesToSide(Side),
    OpenFileLocation(PathBuf),
    Return,
}

pub struct ContentEditorResult {
    pub actions: Vec<ContentEditorAction>,
    /// Which side panel is currently under the pointer (used to route OS drag & drop to Side A or Side B).
    pub pointer_side: Option<Side>,
}

#[derive(Clone, Copy)]
enum RowIcon {
    Up,
    Down,
    MoveRight,
    MoveLeft,
    Delete,
}

pub fn show_content_editor(
    ui: &mut Ui,
    cassette: &mut Cassette,
    lang: Language,
    dragging_files: bool,
) -> ContentEditorResult {
    let mut actions = Vec::new();
    let mut changed = false;
    let mut pointer_side: Option<Side> = None;

    ui.horizontal(|ui| {
        if ui.button(format!("< {}", tr(lang, "Return"))).clicked() {
            actions.push(ContentEditorAction::Return);
        }
        ui.separator();
        ui.label(
            RichText::new(format!("{} — {}", tr(lang, "Edit content...").trim_end_matches("..."), cassette.display_name()))
                .strong()
                .size(16.0),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let is_locked = cassette.write_protected;
            let lock_resp = ui
                .checkbox(
                    &mut cassette.write_protected,
                    RichText::new(tr(lang, "Write-protect tab (read-only)"))
                        .size(12.5)
                        .color(if is_locked {
                            Color32::from_rgb(255, 190, 90)
                        } else {
                            Color32::from_rgb(130, 215, 145)
                        }),
                )
                .on_hover_text(tr(
                    lang,
                    "Simulates the cassette write-protect tab: uncheck to allow recording onto this tape.",
                ));
            if lock_resp.changed() {
                changed = true;
            }
            ui.separator();
            ui.label(
                RichText::new(tr(lang, "Drop audio files onto Side A or Side B to add tracks."))
                    .size(11.5)
                    .color(Color32::from_rgb(148, 154, 166)),
            );
        });
    });
    ui.separator();
    ui.add_space(4.0);

    let mut move_between: Option<(Side, usize)> = None;
    let pointer_pos = ui.ctx().input(|i| i.pointer.hover_pos().or(i.pointer.latest_pos()));

    ui.columns(2, |cols| {
        for (col_idx, side_id) in Side::BOTH.iter().enumerate() {
            let col_rect = cols[col_idx].max_rect();
            let is_pointer_here = pointer_pos.is_some_and(|pos| col_rect.contains(pos));
            if is_pointer_here {
                pointer_side = Some(*side_id);
            }

            let border_col = if dragging_files && is_pointer_here {
                Color32::from_rgb(255, 176, 0)
            } else {
                Color32::from_rgb(54, 58, 66)
            };

            let side = cassette.side_mut(*side_id);
            Frame::new()
                .fill(Color32::from_rgb(22, 24, 29))
                .stroke(Stroke::new(if dragging_files && is_pointer_here { 2.0_f32 } else { 1.0_f32 }, border_col))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(10))
                .show(&mut cols[col_idx], |ui| {
                    ui.set_min_height((ui.available_height() - 4.0).max(200.0));

                    // Side header + Add tracks button
                    ui.horizontal(|ui| {
                        let title = if *side_id == Side::A {
                            tr(lang, "Side A")
                        } else {
                            tr(lang, "Side B")
                        };
                        let dur = side.audio_duration_seconds().round() as u64;
                        ui.label(
                            RichText::new(format!("{title}  ({:02}:{:02})", dur / 60, dur % 60))
                                .strong()
                                .size(15.0)
                                .color(Color32::from_rgb(240, 212, 130)),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button(format!("+ {}", tr(lang, "Add tracks..."))).clicked() {
                                actions.push(ContentEditorAction::AddFilesToSide(*side_id));
                            }
                        });
                    });
                    ui.add_space(6.0);

                    // Strictly aligned 2-column grid for Header line & Body text textboxes
                    let label_w = 84.0;
                    let input_w = (ui.available_width() - label_w - 10.0).max(120.0);
                    egui::Grid::new(("side_textboxes_grid", col_idx))
                        .num_columns(2)
                        .min_col_width(label_w)
                        .spacing([8.0, 6.0])
                        .show(ui, |ui| {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(tr(lang, "Header line:"));
                            });
                            if ui
                                .add(TextEdit::singleline(&mut side.header_line).desired_width(input_w))
                                .changed()
                            {
                                changed = true;
                            }
                            ui.end_row();

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(tr(lang, "Body text:"));
                            });
                            if ui
                                .add(TextEdit::singleline(&mut side.body_text).desired_width(input_w))
                                .changed()
                            {
                                changed = true;
                            }
                            ui.end_row();
                        });

                    ui.add_space(8.0);

                    // Table column header
                    Frame::new()
                        .fill(Color32::from_rgb(32, 35, 42))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(Margin::symmetric(8, 4))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.add_sized(
                                    [24.0, 16.0],
                                    egui::Label::new(
                                        RichText::new("#")
                                            .size(11.0)
                                            .strong()
                                            .color(Color32::from_rgb(156, 162, 174)),
                                    ),
                                );
                                ui.label(
                                    RichText::new(format!("{} / {}", tr(lang, "Title"), tr(lang, "Artist")))
                                        .size(11.0)
                                        .strong()
                                        .color(Color32::from_rgb(156, 162, 174)),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.add_space(98.0); // space above the 4 action icon buttons
                                    ui.label(
                                        RichText::new(tr(lang, "Duration"))
                                            .size(11.0)
                                            .strong()
                                            .color(Color32::from_rgb(156, 162, 174)),
                                    );
                                });
                            });
                        });
                    ui.add_space(4.0);

                    // Collect audio-only indices for safe reorder / transfer / delete
                    let audio_indices: Vec<usize> = side
                        .tracks
                        .iter()
                        .enumerate()
                        .filter_map(|(i, t)| (!t.is_blank()).then_some(i))
                        .collect();

                    let mut swap_op: Option<(usize, usize)> = None;
                    let mut remove_idx: Option<usize> = None;

                    ScrollArea::vertical()
                        .id_salt(("content_side_scroll", col_idx))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for (pos, &raw_idx) in audio_indices.iter().enumerate() {
                                if let Track::Audio(meta) = &side.tracks[raw_idx] {
                                    let secs = meta.track_length.round() as u64;
                                    let missing = meta.is_missing();
                                    let row_bg = if pos % 2 == 0 {
                                        Color32::from_rgb(26, 28, 34)
                                    } else {
                                        Color32::from_rgb(30, 32, 39)
                                    };

                                    Frame::new()
                                        .fill(row_bg)
                                        .corner_radius(CornerRadius::same(4))
                                        .inner_margin(Margin::symmetric(6, 4))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                // Track number
                                                ui.add_sized(
                                                    [22.0, 20.0],
                                                    egui::Label::new(
                                                        RichText::new(format!("{:02}", pos + 1))
                                                            .monospace()
                                                            .size(11.5)
                                                            .color(Color32::from_rgb(142, 148, 160)),
                                                    ),
                                                );

                                                // Reserve fixed right width for duration + 4 icon buttons
                                                let right_controls_w = 152.0;
                                                let text_w = (ui.available_width() - right_controls_w).max(60.0);

                                                let title_col = if missing {
                                                    Color32::from_rgb(230, 102, 102)
                                                } else {
                                                    Color32::from_rgb(230, 234, 242)
                                                };
                                                let display_text = if meta.artist.is_empty() {
                                                    meta.display_title()
                                                } else {
                                                    format!("{} - {}", meta.display_title(), meta.artist)
                                                };

                                                // Attach right-click context menu ONLY to the title label so it never intercepts clicks on the icon buttons!
                                                let title_resp = ui.add_sized(
                                                    [text_w, 20.0],
                                                    egui::Label::new(RichText::new(display_text).size(12.5).color(title_col))
                                                        .truncate()
                                                        .sense(Sense::click()),
                                                );
                                                title_resp.context_menu(|ui| {
                                                    if pos > 0 && ui.button(tr(lang, "Move up")).clicked() {
                                                        swap_op = Some((raw_idx, audio_indices[pos - 1]));
                                                        ui.close_menu();
                                                    }
                                                    if pos + 1 < audio_indices.len() && ui.button(tr(lang, "Move down")).clicked() {
                                                        swap_op = Some((raw_idx, audio_indices[pos + 1]));
                                                        ui.close_menu();
                                                    }
                                                    let other_lbl = if *side_id == Side::A {
                                                        tr(lang, "Move to Side B")
                                                    } else {
                                                        tr(lang, "Move to Side A")
                                                    };
                                                    if ui.button(other_lbl).clicked() {
                                                        move_between = Some((*side_id, raw_idx));
                                                        ui.close_menu();
                                                    }
                                                    if ui.button(tr(lang, "Open file location...")).clicked() {
                                                        actions.push(ContentEditorAction::OpenFileLocation(meta.file.clone()));
                                                        ui.close_menu();
                                                    }
                                                    ui.separator();
                                                    if ui.button(tr(lang, "Remove")).clicked() {
                                                        remove_idx = Some(raw_idx);
                                                        ui.close_menu();
                                                    }
                                                });

                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                    ui.spacing_mut().item_spacing.x = 3.0;

                                                    // 4. Delete button
                                                    if row_icon_button(
                                                        ui,
                                                        RowIcon::Delete,
                                                        true,
                                                        Color32::from_rgb(235, 92, 92),
                                                        tr(lang, "Remove"),
                                                    ) {
                                                        remove_idx = Some(raw_idx);
                                                    }

                                                    // 3. Move to other side button
                                                    let (move_icon, move_tip) = if *side_id == Side::A {
                                                        (RowIcon::MoveRight, tr(lang, "Move to Side B"))
                                                    } else {
                                                        (RowIcon::MoveLeft, tr(lang, "Move to Side A"))
                                                    };
                                                    if row_icon_button(
                                                        ui,
                                                        move_icon,
                                                        true,
                                                        Color32::from_rgb(120, 195, 255),
                                                        move_tip,
                                                    ) {
                                                        move_between = Some((*side_id, raw_idx));
                                                    }

                                                    // 2. Move down button
                                                    let can_down = pos + 1 < audio_indices.len();
                                                    if row_icon_button(
                                                        ui,
                                                        RowIcon::Down,
                                                        can_down,
                                                        Color32::from_rgb(220, 224, 234),
                                                        tr(lang, "Move down"),
                                                    ) {
                                                        swap_op = Some((raw_idx, audio_indices[pos + 1]));
                                                    }

                                                    // 1. Move up button
                                                    let can_up = pos > 0;
                                                    if row_icon_button(
                                                        ui,
                                                        RowIcon::Up,
                                                        can_up,
                                                        Color32::from_rgb(220, 224, 234),
                                                        tr(lang, "Move up"),
                                                    ) {
                                                        swap_op = Some((raw_idx, audio_indices[pos - 1]));
                                                    }

                                                    ui.add_space(4.0);
                                                    ui.label(
                                                        RichText::new(format!("{:02}:{:02}", secs / 60, secs % 60))
                                                            .monospace()
                                                            .size(11.5)
                                                            .color(Color32::from_rgb(165, 172, 184)),
                                                    );
                                                });
                                            });
                                        });
                                    ui.add_space(2.0);
                                }
                            }
                        });

                    if let Some((a, b)) = swap_op {
                        side.tracks.swap(a, b);
                        changed = true;
                    }
                    if let Some(rm) = remove_idx {
                        side.tracks.remove(rm);
                        changed = true;
                    }
                });
        }
    });

    if let Some((from_side, raw_idx)) = move_between {
        let track = cassette.side_mut(from_side).tracks.remove(raw_idx);
        cassette.side_mut(from_side.reverse()).tracks.push(track);
        changed = true;
    }

    if changed {
        cassette.balance_blank_tape();
        actions.push(ContentEditorAction::Changed);
    }

    ContentEditorResult {
        actions,
        pointer_side,
    }
}

/// Pure vector 20×20 icon button (Up, Down, Move Side A/B, Delete) — crisp at every DPI, zero missing glyphs.
fn row_icon_button(ui: &mut Ui, icon: RowIcon, enabled: bool, hover_accent: Color32, tip: &str) -> bool {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(20.0), sense);
    let p = ui.painter();

    let bg = if !enabled {
        Color32::from_rgb(28, 30, 36)
    } else if resp.is_pointer_button_down_on() {
        Color32::from_rgb(24, 26, 32)
    } else if resp.hovered() {
        Color32::from_rgb(56, 60, 70)
    } else {
        Color32::from_rgb(38, 41, 49)
    };
    p.rect_filled(rect, CornerRadius::same(3), bg);
    p.rect_stroke(
        rect,
        CornerRadius::same(3),
        Stroke::new(
            0.8_f32,
            if enabled && resp.hovered() {
                hover_accent
            } else {
                Color32::from_rgb(56, 60, 68)
            },
        ),
        StrokeKind::Inside,
    );

    let fg = if !enabled {
        Color32::from_rgb(80, 84, 94)
    } else if resp.hovered() {
        hover_accent
    } else {
        Color32::from_rgb(196, 202, 214)
    };

    let c = rect.center();
    let r = 4.5;
    let stroke = Stroke::new(1.6_f32, fg);
    match icon {
        RowIcon::Up => {
            p.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(c.x, c.y - r),
                    Pos2::new(c.x + r, c.y + r * 0.75),
                    Pos2::new(c.x - r, c.y + r * 0.75),
                ],
                fg,
                Stroke::NONE,
            ));
        }
        RowIcon::Down => {
            p.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(c.x - r, c.y - r * 0.75),
                    Pos2::new(c.x + r, c.y - r * 0.75),
                    Pos2::new(c.x, c.y + r),
                ],
                fg,
                Stroke::NONE,
            ));
        }
        RowIcon::MoveRight => {
            p.line_segment([Pos2::new(c.x - r, c.y), Pos2::new(c.x + r * 0.4, c.y)], stroke);
            p.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(c.x + r + 0.5, c.y),
                    Pos2::new(c.x, c.y - r * 0.85),
                    Pos2::new(c.x, c.y + r * 0.85),
                ],
                fg,
                Stroke::NONE,
            ));
        }
        RowIcon::MoveLeft => {
            p.line_segment([Pos2::new(c.x - r * 0.4, c.y), Pos2::new(c.x + r, c.y)], stroke);
            p.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(c.x - r - 0.5, c.y),
                    Pos2::new(c.x, c.y - r * 0.85),
                    Pos2::new(c.x, c.y + r * 0.85),
                ],
                fg,
                Stroke::NONE,
            ));
        }
        RowIcon::Delete => {
            let d = 3.8;
            p.line_segment([Pos2::new(c.x - d, c.y - d), Pos2::new(c.x + d, c.y + d)], stroke);
            p.line_segment([Pos2::new(c.x + d, c.y - d), Pos2::new(c.x - d, c.y + d)], stroke);
        }
    }

    let clicked = enabled && resp.clicked();
    resp.on_hover_text(tip);
    clicked
}
