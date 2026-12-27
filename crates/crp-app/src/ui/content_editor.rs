use crp_core::i18n::{Language, tr};
use crp_core::model::{Cassette, Side, Track};
use egui::{Color32, RichText, ScrollArea, Ui};
use std::path::PathBuf;

pub enum ContentEditorAction {
    Changed,
    AddFilesToSide(Side),
    OpenFileLocation(PathBuf),
    Return,
}

pub fn show_content_editor(
    ui: &mut Ui,
    cassette: &mut Cassette,
    lang: Language,
) -> Vec<ContentEditorAction> {
    let mut actions = Vec::new();
    let mut changed = false;

    ui.horizontal(|ui| {
        if ui.button(format!("← {}", tr(lang, "Return"))).clicked() {
            actions.push(ContentEditorAction::Return);
        }
        ui.separator();
        ui.label(
            RichText::new(format!("Content Editor — {}", cassette.display_name()))
                .strong()
                .size(16.0),
        );
    });
    ui.separator();

    let mut move_between: Option<(Side, usize)> = None;

    ui.columns(2, |cols| {
        for (col_idx, side_id) in Side::BOTH.iter().enumerate() {
            let side = cassette.side_mut(*side_id);
            cols[col_idx].vertical(|ui| {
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
                            .size(15.0),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("+ Add tracks...").clicked() {
                            actions.push(ContentEditorAction::AddFilesToSide(*side_id));
                        }
                    });
                });

                ui.horizontal(|ui| {
                    ui.label(tr(lang, "Header line:"));
                    if ui.text_edit_singleline(&mut side.header_line).changed() {
                        changed = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(tr(lang, "Body text:"));
                    if ui.text_edit_singleline(&mut side.body_text).changed() {
                        changed = true;
                    }
                });
                ui.add_space(6.0);

                // Collect audio-only indices for safe reorder/delete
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
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!("{:02}.", pos + 1))
                                            .monospace()
                                            .color(Color32::from_rgb(140, 146, 158)),
                                    );
                                    let text = if meta.artist.is_empty() {
                                        format!("{}  [{:02}:{:02}]", meta.display_title(), secs / 60, secs % 60)
                                    } else {
                                        format!(
                                            "{} - {}  [{:02}:{:02}]",
                                            meta.artist,
                                            meta.display_title(),
                                            secs / 60,
                                            secs % 60
                                        )
                                    };
                                    let lbl = ui.label(
                                        RichText::new(text).color(if missing {
                                            Color32::from_rgb(225, 100, 100)
                                        } else {
                                            Color32::from_rgb(226, 230, 238)
                                        }),
                                    );
                                    lbl.context_menu(|ui| {
                                        if pos > 0 && ui.button(tr(lang, "Move up")).clicked() {
                                            swap_op = Some((raw_idx, audio_indices[pos - 1]));
                                            ui.close_menu();
                                        }
                                        if pos + 1 < audio_indices.len() && ui.button(tr(lang, "Move down")).clicked() {
                                            swap_op = Some((raw_idx, audio_indices[pos + 1]));
                                            ui.close_menu();
                                        }
                                        let other_lbl = if *side_id == Side::A {
                                            "Move to Side B"
                                        } else {
                                            "Move to Side A"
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
                                });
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

    actions
}
