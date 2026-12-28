use crate::ui::gpu_bridge::GpuCassetteBridge;
use crp_core::i18n::{Language, tr};
use crp_core::model::{Cassette, CassetteLibrary};
use crp_core::search::cassette_matches_query;
use egui::{
    Align2, Color32, CornerRadius, FontId, Frame, Margin, Pos2, Rect, RichText, ScrollArea, Sense,
    Stroke, StrokeKind, TextEdit, Ui, Vec2,
};

#[derive(Debug, Clone)]
pub enum LibraryUiAction {
    SelectCassette(usize),
    EditDesign(usize),
    EditContent(usize),
    DeleteCassette(usize),
    OpenAddFilesDialog,
    OpenAddFolderDialog,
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

    let cols = columns.clamp(2, 10);
    // Reserve space for scroll bar + left/right inner margins so cards never clip at edges
    let grid_pad = 8.0;
    let avail_w = (ui.available_width() - 20.0 - grid_pad * 2.0).max(300.0);
    let spacing = 12.0;
    let card_w = ((avail_w - spacing * (cols as f32 - 1.0)) / cols as f32).max(120.0);
    let card_pad = 8.0;
    let img_w = (card_w - card_pad * 2.0).max(80.0);
    let img_h = img_w * (280.0 / 440.0);
    let caption_h = 24.0;
    let card_h = card_pad + img_h + 4.0 + caption_h + card_pad * 0.5;

    let show_drop_tile = !filtering;
    let total_items = visible_indices.len() + usize::from(show_drop_tile);
    let rows = total_items.div_ceil(cols);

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
                                    if resp.hovered() {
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
