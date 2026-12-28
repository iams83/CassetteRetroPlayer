use crate::ui::gpu_bridge::GpuCassetteBridge;
use crp_core::i18n::{Language, tr};
use crp_core::model::{Cassette, CassetteLibrary};
use crp_core::search::cassette_matches_query;
use egui::{
    Align2, Color32, CornerRadius, FontId, Frame, Key, Margin, Pos2, Rect, RichText, ScrollArea,
    Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2,
};

#[derive(Debug, Clone)]
pub enum LibraryUiAction {
    SelectCassette(usize),
    EditDesign(usize),
    EditContent(usize),
    DeleteCassette(usize),
    OpenAddFilesDialog,
    OpenAddFolderDialog,
    CreateBlankCassette(u32),
    SortAlphabetically,
    FindMissingFiles,
    ChangeColumns(i32),
}

/// Renders the scrollable retro cassette shelf with GPU-rendered 3D thumbnails and live track filter.
#[allow(clippy::too_many_arguments)]
pub fn show_library_view(
    ui: &mut Ui,
    render_state: &egui_wgpu::RenderState,
    gpu: &mut GpuCassetteBridge,
    cassettes: &[Cassette],
    columns: usize,
    missing_count: usize,
    filter_query: &mut String,
    focus_filter: &mut bool,
    show_list_panel: &mut bool,
    selected_slot: &mut Option<usize>,
    lang: Language,
) -> Vec<LibraryUiAction> {
    let mut actions = Vec::new();

    // Ctrl + mouse wheel adjusts shelf column count (matches Java CassetteLibraryWidget)
    if ui.input(|i| i.modifiers.ctrl) {
        let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll_y.abs() > 1.0 {
            actions.push(LibraryUiAction::ChangeColumns(if scroll_y > 0.0 { -1 } else { 1 }));
        }
    }

    let filtering = !filter_query.trim().is_empty();
    let visible_indices: Vec<usize> = cassettes
        .iter()
        .enumerate()
        .filter(|(_, c)| !filtering || cassette_matches_query(c, filter_query))
        .map(|(i, _)| i)
        .collect();

    let cols = columns.clamp(2, 10);
    let mut kb_moved = false;
    if visible_indices.is_empty() {
        *selected_slot = None;
    } else {
        if let Some(slot) = *selected_slot {
            if slot >= visible_indices.len() {
                *selected_slot = Some(visible_indices.len() - 1);
            }
        }
        if !ui.ctx().wants_keyboard_input() {
            let last = visible_indices.len() - 1;
            if ui.input(|i| i.key_pressed(Key::ArrowRight)) {
                *selected_slot = Some(selected_slot.map_or(0, |s| (s + 1).min(last)));
                kb_moved = true;
            } else if ui.input(|i| i.key_pressed(Key::ArrowLeft)) {
                *selected_slot = Some(selected_slot.map_or(0, |s| s.saturating_sub(1)));
                kb_moved = true;
            } else if ui.input(|i| i.key_pressed(Key::ArrowDown)) {
                *selected_slot = Some(selected_slot.map_or(0, |s| (s + cols).min(last)));
                kb_moved = true;
            } else if ui.input(|i| i.key_pressed(Key::ArrowUp)) {
                *selected_slot = Some(selected_slot.map_or(0, |s| s.saturating_sub(cols)));
                kb_moved = true;
            } else if ui.input(|i| i.key_pressed(Key::Enter)) {
                if let Some(slot) = *selected_slot {
                    actions.push(LibraryUiAction::SelectCassette(visible_indices[slot]));
                }
            }
        }
    }

    // Top subtle shelf bar with live search input field
    Frame::new()
        .inner_margin(Margin::symmetric(6, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let count_text = if filtering {
                    format!("{} / {} cassettes", visible_indices.len(), cassettes.len())
                } else {
                    format!("{} cassettes", cassettes.len())
                };
                ui.label(
                    RichText::new(count_text)
                        .color(Color32::from_rgb(175, 180, 190))
                        .size(13.0),
                );
                ui.separator();

                // Live inline "Find a track" filter textbox
                let search_resp = ui.add(
                    TextEdit::singleline(filter_query)
                        .hint_text(tr(lang, "Find a track"))
                        .desired_width(220.0),
                );
                if *focus_filter {
                    search_resp.request_focus();
                    *focus_filter = false;
                }
                if !filter_query.is_empty()
                    && ui
                        .small_button("X")
                        .on_hover_text(tr(lang, "Close"))
                        .clicked()
                {
                    filter_query.clear();
                }

                ui.separator();
                if ui.button(format!("+ {}", tr(lang, "Add folder..."))).clicked() {
                    actions.push(LibraryUiAction::OpenAddFolderDialog);
                }
                ui.menu_button(format!("+ {}", tr(lang, "New blank cassette")), |ui| {
                    for &mins in Cassette::BLANK_TAPE_LENGTHS {
                        let lbl = format!("C-{mins}  ({} min / side)", mins / 2);
                        if ui.button(lbl).clicked() {
                            actions.push(LibraryUiAction::CreateBlankCassette(mins));
                            ui.close_menu();
                        }
                    }
                });
                if !CassetteLibrary::cassettes_are_sorted(cassettes)
                    && ui
                        .button(tr(lang, "Sort"))
                        .on_hover_text(tr(lang, "Sort cassettes alphabetically"))
                        .clicked()
                {
                    actions.push(LibraryUiAction::SortAlphabetically);
                }
                let miss_lbl = if missing_count > 0 {
                    format!("{} ({missing_count})", tr(lang, "Find missing files..."))
                } else {
                    tr(lang, "Find missing files...").to_string()
                };
                if ui.button(miss_lbl).clicked() {
                    actions.push(LibraryUiAction::FindMissingFiles);
                }
                let list_btn = egui::Button::new(
                    RichText::new(tr(lang, "List")).color(if *show_list_panel {
                        Color32::from_rgb(255, 200, 86)
                    } else {
                        Color32::from_rgb(218, 222, 230)
                    }),
                )
                .stroke(if *show_list_panel {
                    Stroke::new(1.2_f32, Color32::from_rgb(255, 176, 0))
                } else {
                    Stroke::NONE
                });
                if ui
                    .add(list_btn)
                    .on_hover_text(tr(lang, "Show/hide cassette names list"))
                    .clicked()
                {
                    *show_list_panel = !*show_list_panel;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("+").on_hover_text("More columns").clicked() {
                        actions.push(LibraryUiAction::ChangeColumns(1));
                    }
                    ui.label(
                        RichText::new(format!("{columns} cols"))
                            .size(12.0)
                            .color(Color32::from_rgb(160, 165, 174)),
                    );
                    if ui.small_button("-").on_hover_text("Fewer columns").clicked() {
                        actions.push(LibraryUiAction::ChangeColumns(-1));
                    }
                });
            });
        });

    ui.separator();
    ui.add_space(4.0);

    if filtering && visible_indices.is_empty() {
        ui.centered_and_justified(|ui| {
            ui.label(
                RichText::new(tr(lang, "No matching tracks found."))
                    .size(15.0)
                    .color(Color32::from_rgb(165, 170, 182)),
            );
        });
        return actions;
    }

    let total_avail = ui.available_size();
    let list_gap = if *show_list_panel { 10.0 } else { 0.0 };
    let list_w = if *show_list_panel {
        (total_avail.x * 0.27).clamp(220.0, 340.0)
    } else {
        0.0
    };
    let grid_area_w = (total_avail.x - list_w - list_gap).max(260.0);

    // Reserve space for scroll bar + left/right inner margins so cards never clip at edges
    let grid_pad = 8.0;
    let avail_w = (grid_area_w - 20.0 - grid_pad * 2.0).max(200.0);
    let spacing = 12.0;
    let card_w = ((avail_w - spacing * (cols as f32 - 1.0)) / cols as f32).max(110.0);
    let card_pad = 8.0;
    let img_w = (card_w - card_pad * 2.0).max(80.0);
    let img_h = img_w * (280.0 / 440.0);
    let caption_h = 24.0;
    let card_h = card_pad + img_h + 4.0 + caption_h + card_pad * 0.5;

    let show_drop_tile = !filtering;
    let total_items = visible_indices.len() + usize::from(show_drop_tile);
    let rows = total_items.div_ceil(cols);

    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(grid_area_w, total_avail.y),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ScrollArea::vertical()
                    .id_salt("cassette_shelf_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        Frame::new()
                            .inner_margin(Margin::same(grid_pad as i8))
                            .show(ui, |ui| {
                                for r in 0..rows {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = spacing;
                                        for c in 0..cols {
                                            let slot_idx = r * cols + c;
                                            if slot_idx < visible_indices.len() {
                                                let orig_idx = visible_indices[slot_idx];
                                                let cassette = &cassettes[orig_idx];
                                                let tex_id = gpu.thumbnail_for(render_state, orig_idx, cassette);
                                                let (card_rect, resp) = ui.allocate_exact_size(
                                                    Vec2::new(card_w, card_h),
                                                    Sense::click(),
                                                );
                                                let img_rect = Rect::from_min_size(
                                                    Pos2::new(card_rect.left() + card_pad, card_rect.top() + card_pad),
                                                    Vec2::new(img_w, img_h),
                                                );
                                                let caption_rect = Rect::from_min_max(
                                                    Pos2::new(card_rect.left() + card_pad, img_rect.bottom() + 4.0),
                                                    Pos2::new(card_rect.right() - card_pad, card_rect.bottom() - 3.0),
                                                );

                                                // Selection highlight stays strictly INSIDE card_rect (wraps image + caption cleanly)
                                                let kb_selected = *selected_slot == Some(slot_idx);
                                                if kb_selected && kb_moved {
                                                    ui.scroll_to_rect(card_rect, None);
                                                }
                                                let highlighted = resp.hovered() || kb_selected;
                                                if highlighted {
                                                    ui.painter().rect_filled(
                                                        card_rect,
                                                        CornerRadius::same(10),
                                                        Color32::from_rgba_unmultiplied(255, 190, 70, 28),
                                                    );
                                                    ui.painter().rect_stroke(
                                                        card_rect,
                                                        CornerRadius::same(10),
                                                        Stroke::new(2.0_f32, Color32::from_rgb(255, 176, 0)),
                                                        StrokeKind::Inside,
                                                    );
                                                } else {
                                                    ui.painter().rect_filled(
                                                        card_rect,
                                                        CornerRadius::same(10),
                                                        Color32::from_rgba_unmultiplied(255, 255, 255, 5),
                                                    );
                                                }

                                                // Soft contact shadow under cassette
                                                ui.painter().rect_filled(
                                                    img_rect.shrink(4.0).translate(Vec2::new(3.0, 5.0)),
                                                    CornerRadius::same(8),
                                                    Color32::from_rgba_unmultiplied(0, 0, 0, 72),
                                                );

                                                // GPU 3D thumbnail image
                                                ui.painter().image(
                                                    tex_id,
                                                    img_rect,
                                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                                    Color32::WHITE,
                                                );

                                                // Caption cleanly below image, clipped inside card width
                                                let raw_title = cassette.display_name();
                                                let title = if raw_title.is_empty() {
                                                    "Untitled Mixtape"
                                                } else {
                                                    raw_title
                                                };
                                                let max_chars = ((img_w / 7.2) as usize).max(10);
                                                let fitted = truncate_title(title, max_chars);
                                                let cap_painter = ui.painter().with_clip_rect(caption_rect);
                                                cap_painter.text(
                                                    caption_rect.center(),
                                                    Align2::CENTER_CENTER,
                                                    fitted,
                                                    FontId::proportional(12.0),
                                                    if resp.hovered() {
                                                        Color32::from_rgb(255, 212, 110)
                                                    } else {
                                                        Color32::from_rgb(206, 210, 218)
                                                    },
                                                );

                                                if resp.clicked() {
                                                    *selected_slot = Some(slot_idx);
                                                    actions.push(LibraryUiAction::SelectCassette(orig_idx));
                                                }

                                                let tip = format!(
                                                    "A: {}\nB: {}",
                                                    cassette.side_a.header_line, cassette.side_b.header_line
                                                );
                                                resp.clone().on_hover_text(tip);

                                                resp.context_menu(|ui| {
                                                    if ui.button(tr(lang, "Edit case design...")).clicked() {
                                                        actions.push(LibraryUiAction::EditDesign(orig_idx));
                                                        ui.close_menu();
                                                    }
                                                    if ui.button(tr(lang, "Edit content...")).clicked() {
                                                        actions.push(LibraryUiAction::EditContent(orig_idx));
                                                        ui.close_menu();
                                                    }
                                                    ui.menu_button(tr(lang, "New blank cassette"), |ui| {
                                                        for &mins in Cassette::BLANK_TAPE_LENGTHS {
                                                            if ui.button(format!("C-{mins}")).clicked() {
                                                                actions.push(LibraryUiAction::CreateBlankCassette(mins));
                                                                ui.close_menu();
                                                            }
                                                        }
                                                    });
                                                    ui.separator();
                                                    if ui.button(tr(lang, "Delete")).clicked() {
                                                        actions.push(LibraryUiAction::DeleteCassette(orig_idx));
                                                        ui.close_menu();
                                                    }
                                                });
                                            } else if show_drop_tile && slot_idx == visible_indices.len() {
                                                // "Drag music files to create a new cassette" tile matching card dimensions
                                                let (card_rect, resp) = ui.allocate_exact_size(
                                                    Vec2::new(card_w, card_h),
                                                    Sense::click(),
                                                );
                                                let inner = card_rect.shrink(4.0);
                                                let border_col = if resp.hovered() {
                                                    Color32::from_rgb(255, 176, 0)
                                                } else {
                                                    Color32::from_rgb(86, 92, 104)
                                                };
                                                ui.painter().rect_filled(
                                                    inner,
                                                    CornerRadius::same(10),
                                                    Color32::from_rgba_unmultiplied(32, 35, 42, 170),
                                                );
                                                ui.painter().rect_stroke(
                                                    inner,
                                                    CornerRadius::same(10),
                                                    Stroke::new(1.8_f32, border_col),
                                                    StrokeKind::Inside,
                                                );
                                                let clipped = ui.painter().with_clip_rect(inner.shrink(8.0));
                                                clipped.text(
                                                    Pos2::new(inner.center().x, inner.center().y - 11.0),
                                                    Align2::CENTER_CENTER,
                                                    format!("+  {}", tr(lang, "Drag music files")),
                                                    FontId::proportional((card_w * 0.062).clamp(11.0, 15.5)),
                                                    Color32::from_rgb(218, 222, 230),
                                                );
                                                clipped.text(
                                                    Pos2::new(inner.center().x, inner.center().y + 11.0),
                                                    Align2::CENTER_CENTER,
                                                    tr(lang, "to create a new cassette."),
                                                    FontId::proportional((card_w * 0.052).clamp(10.0, 13.0)),
                                                    Color32::from_rgb(152, 158, 170),
                                                );
                                                if resp.clicked() {
                                                    actions.push(LibraryUiAction::OpenAddFilesDialog);
                                                }
                                                resp.on_hover_text("Click to browse audio files, or drag & drop files, folders, or playlists anywhere in the window");
                                            }
                                        }
                                    });
                                    ui.add_space(spacing);
                                }
                            });
                    });
            },
        );

        if *show_list_panel {
            ui.add_space(6.0);
            ui.allocate_ui_with_layout(
                Vec2::new(list_w, total_avail.y),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    Frame::new()
                        .fill(Color32::from_rgb(22, 24, 29))
                        .stroke(Stroke::new(1.2_f32, Color32::from_rgb(56, 60, 68)))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(10.0)
                        .show(ui, |ui| {
                            ui.set_height((total_avail.y - 4.0).max(120.0));
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "{} ({})",
                                        tr(lang, "List"),
                                        visible_indices.len()
                                    ))
                                    .strong()
                                    .size(13.5)
                                    .color(Color32::from_rgb(235, 238, 244)),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.small_button("X").on_hover_text(tr(lang, "Close")).clicked() {
                                        *show_list_panel = false;
                                    }
                                });
                            });
                            ui.separator();

                            ScrollArea::vertical()
                                .id_salt("cassette_names_list_scroll")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    for (pos, &orig_idx) in visible_indices.iter().enumerate() {
                                        let cassette = &cassettes[orig_idx];
                                        let raw_title = cassette.display_name();
                                        let title = if raw_title.is_empty() {
                                            "Untitled Mixtape"
                                        } else {
                                            raw_title
                                        };
                                        let row_w = ui.available_width();
                                        let row_h = 24.0;
                                        let (row_rect, resp) = ui.allocate_exact_size(
                                            Vec2::new(row_w, row_h),
                                            Sense::click(),
                                        );
                                        if resp.hovered() {
                                            ui.painter().rect_filled(
                                                row_rect,
                                                CornerRadius::same(4),
                                                Color32::from_rgba_unmultiplied(255, 180, 50, 38),
                                            );
                                        }

                                        let num_str = format!("{:02}.", pos + 1);
                                        ui.painter().text(
                                            Pos2::new(row_rect.left() + 6.0, row_rect.center().y),
                                            Align2::LEFT_CENTER,
                                            &num_str,
                                            FontId::monospace(11.0),
                                            Color32::from_rgb(138, 144, 156),
                                        );

                                        let text_left = row_rect.left() + 30.0;
                                        let clip = Rect::from_min_max(
                                            Pos2::new(text_left, row_rect.top()),
                                            Pos2::new((row_rect.right() - 6.0).max(text_left + 16.0), row_rect.bottom()),
                                        );
                                        ui.painter().with_clip_rect(clip).text(
                                            Pos2::new(text_left, row_rect.center().y),
                                            Align2::LEFT_CENTER,
                                            title,
                                            FontId::proportional(12.5),
                                            if resp.hovered() {
                                                Color32::from_rgb(255, 212, 110)
                                            } else {
                                                Color32::from_rgb(214, 218, 226)
                                            },
                                        );

                                        if resp.clicked() {
                                            actions.push(LibraryUiAction::SelectCassette(orig_idx));
                                        }
                                        resp.clone().on_hover_text(title);
                                        resp.context_menu(|ui| {
                                            if ui.button(tr(lang, "Edit case design...")).clicked() {
                                                actions.push(LibraryUiAction::EditDesign(orig_idx));
                                                ui.close_menu();
                                            }
                                            if ui.button(tr(lang, "Edit content...")).clicked() {
                                                actions.push(LibraryUiAction::EditContent(orig_idx));
                                                ui.close_menu();
                                            }
                                            ui.separator();
                                            if ui.button(tr(lang, "Delete")).clicked() {
                                                actions.push(LibraryUiAction::DeleteCassette(orig_idx));
                                                ui.close_menu();
                                            }
                                        });
                                    }
                                });
                        });
                },
            );
        }
    });

    actions
}

fn truncate_title(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(3)).collect();
        out.push_str("...");
        out
    }
}
