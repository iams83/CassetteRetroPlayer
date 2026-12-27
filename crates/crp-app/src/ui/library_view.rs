use crate::ui::gpu_bridge::GpuCassetteBridge;
use crp_core::i18n::{Language, tr};
use crp_core::model::Cassette;
use egui::{
    Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, ScrollArea, Sense, Stroke,
    StrokeKind, Ui, Vec2,
};

#[derive(Debug, Clone)]
pub enum LibraryUiAction {
    SelectAndPlay(usize),
    EditDesign(usize),
    EditContent(usize),
    DeleteCassette(usize),
    OpenAddFilesDialog,
    OpenSearch,
    FindMissingFiles,
    ChangeColumns(i32),
}

/// Renders the scrollable retro cassette shelf with GPU-rendered 3D thumbnails.
pub fn show_library_view(
    ui: &mut Ui,
    render_state: &egui_wgpu::RenderState,
    gpu: &mut GpuCassetteBridge,
    cassettes: &[Cassette],
    columns: usize,
    missing_count: usize,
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

    // Top subtle shelf bar
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("{} cassettes", cassettes.len()))
                .color(Color32::from_rgb(175, 180, 190))
                .size(13.0),
        );
        ui.separator();
        if ui.button(format!("🔍 {}", tr(lang, "Find a track"))).clicked() {
            actions.push(LibraryUiAction::OpenSearch);
        }
        let miss_lbl = if missing_count > 0 {
            format!("⚠ {} ({missing_count})", tr(lang, "Find missing files..."))
        } else {
            format!("📁 {}", tr(lang, "Find missing files..."))
        };
        if ui.button(miss_lbl).clicked() {
            actions.push(LibraryUiAction::FindMissingFiles);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("+").on_hover_text("More columns").clicked() {
                actions.push(LibraryUiAction::ChangeColumns(1));
            }
            ui.label(RichText::new(format!("{columns} cols")).size(12.0).color(Color32::from_rgb(160, 165, 174)));
            if ui.small_button("−").on_hover_text("Fewer columns").clicked() {
                actions.push(LibraryUiAction::ChangeColumns(-1));
            }
        });
    });
    ui.add_space(4.0);

    let cols = columns.clamp(2, 10);
    let avail_w = (ui.available_width() - 16.0).max(320.0);
    let spacing = 14.0;
    let tile_w = ((avail_w - spacing * (cols as f32 - 1.0)) / cols as f32).max(110.0);
    let tile_h = tile_w * (496.0 / 792.0);
    let total_items = cassettes.len() + 1; // +1 for "Drag music files" drop tile
    let rows = total_items.div_ceil(cols);

    ScrollArea::vertical()
        .id_salt("cassette_shelf_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for r in 0..rows {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = spacing;
                    for c in 0..cols {
                        let idx = r * cols + c;
                        if idx < cassettes.len() {
                            let cassette = &cassettes[idx];
                            let tex_id = gpu.thumbnail_for(render_state, idx, cassette);
                            let (rect, resp) = ui.allocate_exact_size(
                                Vec2::new(tile_w, tile_h + 22.0),
                                Sense::click(),
                            );
                            let img_rect = Rect::from_min_size(rect.min, Vec2::new(tile_w, tile_h));

                            if resp.hovered() {
                                ui.painter().rect_filled(
                                    img_rect.expand(4.0),
                                    CornerRadius::same(10),
                                    Color32::from_rgba_unmultiplied(255, 190, 70, 38),
                                );
                                ui.painter().rect_stroke(
                                    img_rect.expand(4.0),
                                    CornerRadius::same(10),
                                    Stroke::new(2.0_f32, Color32::from_rgb(255, 176, 0)),
                                    StrokeKind::Outside,
                                );
                            }

                            // Soft contact shadow
                            ui.painter().rect_filled(
                                img_rect.shrink(6.0).translate(Vec2::new(4.0, 6.0)),
                                CornerRadius::same(10),
                                Color32::from_rgba_unmultiplied(0, 0, 0, 75),
                            );

                            // GPU 3D thumbnail image
                            ui.painter().image(
                                tex_id,
                                img_rect,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                Color32::WHITE,
                            );

                            // Caption below cassette
                            let title = cassette.display_name();
                            ui.painter().text(
                                Pos2::new(rect.center().x, img_rect.bottom() + 11.0),
                                Align2::CENTER_CENTER,
                                if title.is_empty() { "Untitled Mixtape" } else { title },
                                FontId::proportional(12.5),
                                if resp.hovered() {
                                    Color32::from_rgb(255, 212, 110)
                                } else {
                                    Color32::from_rgb(206, 210, 218)
                                },
                            );

                            if resp.clicked() {
                                actions.push(LibraryUiAction::SelectAndPlay(idx));
                            }

                            let tip = format!(
                                "A: {}\nB: {}",
                                cassette.side_a.header_line, cassette.side_b.header_line
                            );
                            resp.clone().on_hover_text(tip);

                            resp.context_menu(|ui| {
                                if ui.button(tr(lang, "Edit case design...")).clicked() {
                                    actions.push(LibraryUiAction::EditDesign(idx));
                                    ui.close_menu();
                                }
                                if ui.button(tr(lang, "Edit content...")).clicked() {
                                    actions.push(LibraryUiAction::EditContent(idx));
                                    ui.close_menu();
                                }
                                ui.separator();
                                if ui.button(tr(lang, "Delete")).clicked() {
                                    actions.push(LibraryUiAction::DeleteCassette(idx));
                                    ui.close_menu();
                                }
                            });
                        } else if idx == cassettes.len() {
                            // "Drag music files to create a new cassette" tile
                            let (rect, resp) = ui.allocate_exact_size(
                                Vec2::new(tile_w, tile_h + 22.0),
                                Sense::click(),
                            );
                            let card = Rect::from_min_size(rect.min, Vec2::new(tile_w, tile_h)).shrink(8.0);
                            let border_col = if resp.hovered() {
                                Color32::from_rgb(255, 176, 0)
                            } else {
                                Color32::from_rgb(95, 102, 114)
                            };
                            ui.painter().rect_filled(
                                card,
                                CornerRadius::same(14),
                                Color32::from_rgba_unmultiplied(32, 35, 42, 160),
                            );
                            ui.painter().rect_stroke(
                                card,
                                CornerRadius::same(14),
                                Stroke::new(2.0_f32, border_col),
                                StrokeKind::Inside,
                            );
                            ui.painter().text(
                                Pos2::new(card.center().x, card.center().y - 12.0),
                                Align2::CENTER_CENTER,
                                format!("+  {}", tr(lang, "Drag music files")),
                                FontId::proportional((tile_w * 0.068).clamp(11.0, 17.0)),
                                Color32::from_rgb(218, 222, 230),
                            );
                            ui.painter().text(
                                Pos2::new(card.center().x, card.center().y + 12.0),
                                Align2::CENTER_CENTER,
                                tr(lang, "to create a new cassette."),
                                FontId::proportional((tile_w * 0.056).clamp(10.0, 14.0)),
                                Color32::from_rgb(152, 158, 170),
                            );
                            if resp.clicked() {
                                actions.push(LibraryUiAction::OpenAddFilesDialog);
                            }
                            resp.on_hover_text("Click to browse audio files or drop files/playlists anywhere in the window");
                        }
                    }
                });
                ui.add_space(10.0);
            }
        });

    actions
}
