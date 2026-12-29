use crate::ui::gpu_bridge::GpuCassetteBridge;
use crp_core::i18n::{Language, tr};
use crp_core::model::{Cassette, CassetteLibrary, ShelfFolder, ShelfItem};
use crp_core::search::cassette_matches_query;
use egui::{
    Align2, Area, Color32, CornerRadius, CursorIcon, FontId, Frame, Id, Key, LayerId, Margin,
    Order, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2,
};
use std::collections::HashMap;

const DRAG_START_THRESHOLD_PX: f32 = 8.0;

#[derive(Debug, Clone)]
pub enum LibraryUiAction {
    SelectCassette(usize),
    EditDesign(usize),
    EditContent(usize),
    DeleteCassette(usize),
    MoveShelfItem {
        item: ShelfItem,
        target_row: i32,
        target_col: usize,
    },
    CreateFolder {
        target_cassette: usize,
        dragged_cassette: usize,
    },
    AddToFolder {
        cassette: usize,
        folder_id: String,
    },
    ExtractToShelf {
        cassette: usize,
        target_row: i32,
        target_col: usize,
    },
    RemoveFromFolder(usize),
    ReorderInFolder {
        folder_id: String,
        cassette: usize,
        target_slot: usize,
    },
    RenameFolder {
        folder_id: String,
        new_name: String,
    },
    SortFolder(String),
    UngroupFolder(String),
    OpenAddFilesDialog,
    OpenAddFolderDialog,
    CreateBlankCassette(u32),
    SortAlphabetically,
    FindMissingFiles,
    ChangeColumns(i32),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum AnimKey {
    Cassette(usize),
    Folder(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum DragPayload {
    LooseCassette(usize),
    Folder {
        folder_idx: usize,
        folder_id: String,
    },
    FolderCassette {
        cassette_idx: usize,
        source_folder_id: String,
        exited_folder: bool,
    },
}

impl DragPayload {
    fn is_folder(&self) -> bool {
        matches!(self, Self::Folder { .. })
    }

    fn cassette_idx(&self) -> Option<usize> {
        match *self {
            Self::LooseCassette(i) | Self::FolderCassette { cassette_idx: i, .. } => Some(i),
            Self::Folder { .. } => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum HoverDropTarget {
    ShelfSlot { row: i32, col: usize },
    MergeIntoNewFolder { target_cassette: usize },
    AddToExistingFolder { folder_id: String },
    FolderInternalSlot { folder_id: String, slot: usize },
}

#[derive(Debug, Clone)]
struct PendingDrag {
    payload: DragPayload,
    press_pos: Pos2,
    grab_offset: Vec2,
    card_size: Vec2,
}

#[derive(Debug, Clone)]
struct ActiveDrag {
    payload: DragPayload,
    grab_offset: Vec2,
    card_size: Vec2,
    hover_target: Option<HoverDropTarget>,
}

/// Interactive drag-and-drop, smooth cascade animation, and iPhone-style folder overlay state.
#[derive(Debug, Default)]
pub struct ShelfDragState {
    pending: Option<PendingDrag>,
    active: Option<ActiveDrag>,
    anim_pos: HashMap<AnimKey, Vec2>,
    just_ended: bool,
    /// Currently open single-level folder modal (`folder.id`), if any.
    pub open_folder_id: Option<String>,
    /// Live text buffer for editing the open folder's name inline.
    pub folder_name_draft: String,
    /// When `true`, focuses and selects all text in the open folder's title input on next frame.
    pub focus_folder_rename: bool,
}

impl ShelfDragState {
    pub fn is_dragging(&self) -> bool {
        self.active.is_some()
    }

    pub fn open_folder(&mut self, folder: &ShelfFolder, focus_rename: bool) {
        self.open_folder_id = Some(folder.id.clone());
        self.folder_name_draft = folder.name.clone();
        self.focus_folder_rename = focus_rename;
    }

    pub fn close_folder(&mut self) {
        self.open_folder_id = None;
        self.focus_folder_rename = false;
    }

    pub fn clear_drag(&mut self) {
        self.pending = None;
        self.active = None;
        self.anim_pos.clear();
        self.just_ended = false;
    }

    pub fn clear(&mut self) {
        self.clear_drag();
        self.close_folder();
    }

    /// Remaps animated positions after `library.cassettes` is permuted (`new_to_old[new] = old`).
    pub fn apply_permutation(&mut self, new_to_old: &[usize]) {
        let mut old = std::mem::take(&mut self.anim_pos);
        // Preserve folder entries directly by stable folder id
        for (k, v) in old.iter() {
            if matches!(k, AnimKey::Folder(_)) {
                self.anim_pos.insert(k.clone(), *v);
            }
        }
        for (new_idx, &old_idx) in new_to_old.iter().enumerate() {
            if let Some(p) = old.remove(&AnimKey::Cassette(old_idx)) {
                self.anim_pos.insert(AnimKey::Cassette(new_idx), p);
            }
        }
    }
}

/// Renders the scrollable retro cassette shelf with GPU-rendered 3D thumbnails,
/// single-level iPhone-style folders, spatial drag-and-drop with cascading displacement,
/// and live track filtering.
#[allow(clippy::too_many_arguments)]
pub fn show_library_view(
    ui: &mut Ui,
    render_state: &egui_wgpu::RenderState,
    gpu: &mut GpuCassetteBridge,
    library: &CassetteLibrary,
    columns: usize,
    missing_count: usize,
    loudness_progress: Option<(usize, usize)>,
    filter_query: &mut String,
    focus_filter: &mut bool,
    show_list_panel: &mut bool,
    selected_slot: &mut Option<usize>,
    shelf_drag: &mut ShelfDragState,
    lang: Language,
) -> Vec<LibraryUiAction> {
    let mut actions = Vec::new();
    shelf_drag.just_ended = false;

    let cassettes = &library.cassettes;

    // Close open folder automatically if it was deleted/pruned or user starts typing in search
    let filtering = !filter_query.trim().is_empty();
    if filtering {
        shelf_drag.close_folder();
    } else if let Some(ref fid) = shelf_drag.open_folder_id {
        if library.folder_by_id(fid).is_none() {
            shelf_drag.close_folder();
        }
    }

    // Ctrl + mouse wheel adjusts shelf column count (when no folder modal is open)
    if shelf_drag.open_folder_id.is_none() && ui.input(|i| i.modifiers.ctrl) {
        let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll_y.abs() > 1.0 {
            actions.push(LibraryUiAction::ChangeColumns(if scroll_y > 0.0 {
                -1
            } else {
                1
            }));
        }
    }

    let external_files_hovered = ui.input(|i| !i.raw.hovered_files.is_empty());
    let cols = columns.clamp(2, 10);

    // Filtered flat matches (across ALL cassettes, including those inside folders)
    let visible_indices: Vec<usize> = cassettes
        .iter()
        .enumerate()
        .filter(|(_, c)| !filtering || cassette_matches_query(c, filter_query))
        .map(|(i, _)| i)
        .collect();

    // Top-level shelf layout (loose cassettes + single-level folders) when not filtering
    let top_layout: Vec<(ShelfItem, (usize, usize))> = if filtering {
        Vec::new()
    } else {
        library.resolved_top_level_layout(cols)
    };
    let top_positions: Vec<(usize, usize)> = top_layout.iter().map(|&(_, pos)| pos).collect();

    if filtering || external_files_hovered || cassettes.is_empty() {
        shelf_drag.pending = None;
        shelf_drag.active = None;
    }

    let modal_open = shelf_drag.open_folder_id.is_some();

    // Keyboard navigation on the shelf (disabled while a folder modal is open or dragging)
    let mut kb_moved = false;
    let nav_count = if filtering {
        visible_indices.len()
    } else {
        top_layout.len()
    };
    if nav_count == 0 {
        *selected_slot = None;
    } else {
        if let Some(slot) = *selected_slot {
            if slot >= nav_count {
                *selected_slot = Some(nav_count - 1);
            }
        }
        if !ui.ctx().wants_keyboard_input() && !shelf_drag.is_dragging() && !modal_open {
            let last = nav_count - 1;
            if ui.input(|i| i.key_pressed(Key::ArrowRight)) {
                *selected_slot = Some(selected_slot.map_or(0, |s| (s + 1).min(last)));
                kb_moved = true;
            } else if ui.input(|i| i.key_pressed(Key::ArrowLeft)) {
                *selected_slot = Some(selected_slot.map_or(0, |s| s.saturating_sub(1)));
                kb_moved = true;
            } else if ui.input(|i| i.key_pressed(Key::ArrowDown)) {
                *selected_slot = Some(selected_slot.map_or(0, |cur| {
                    if filtering {
                        (cur + cols).min(last)
                    } else {
                        navigate_vertical(&top_positions, cur, 1)
                    }
                }));
                kb_moved = true;
            } else if ui.input(|i| i.key_pressed(Key::ArrowUp)) {
                *selected_slot = Some(selected_slot.map_or(0, |cur| {
                    if filtering {
                        cur.saturating_sub(cols)
                    } else {
                        navigate_vertical(&top_positions, cur, -1)
                    }
                }));
                kb_moved = true;
            } else if ui.input(|i| i.key_pressed(Key::Enter)) {
                if let Some(slot) = *selected_slot {
                    if filtering {
                        actions.push(LibraryUiAction::SelectCassette(visible_indices[slot]));
                    } else if let Some(&(item, _)) = top_layout.get(slot) {
                        match item {
                            ShelfItem::Cassette(c_idx) => {
                                actions.push(LibraryUiAction::SelectCassette(c_idx));
                            }
                            ShelfItem::Folder(f_idx) => {
                                if let Some(folder) = library.folders.get(f_idx) {
                                    shelf_drag.open_folder(folder, false);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Top subtle shelf bar with live search input field
    Frame::new()
        .inner_margin(Margin::symmetric(6, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let cassettes_word = if cassettes.len() == 1 {
                    tr(lang, "cassette")
                } else {
                    tr(lang, "cassettes")
                };
                let folders_word = if library.folders.len() == 1 {
                    tr(lang, "folder")
                } else {
                    tr(lang, "folders")
                };
                let count_text = if filtering {
                    format!(
                        "{} / {} {cassettes_word}",
                        visible_indices.len(),
                        cassettes.len()
                    )
                } else if !library.folders.is_empty() {
                    format!(
                        "{} {cassettes_word} ({} {folders_word})",
                        cassettes.len(),
                        library.folders.len()
                    )
                } else {
                    format!("{} {cassettes_word}", cassettes.len())
                };
                ui.label(
                    RichText::new(count_text)
                        .color(Color32::from_rgb(175, 180, 190))
                        .size(13.0),
                );
                ui.separator();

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
                if !library.is_sorted_alphabetically_with_columns(cols)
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
                    if ui
                        .small_button("+")
                        .on_hover_text(tr(lang, "More columns"))
                        .clicked()
                    {
                        actions.push(LibraryUiAction::ChangeColumns(1));
                    }
                    ui.label(
                        RichText::new(format!("{columns} {}", tr(lang, "cols")))
                            .size(12.0)
                            .color(Color32::from_rgb(160, 165, 174)),
                    );
                    if ui
                        .small_button("-")
                        .on_hover_text(tr(lang, "Fewer columns"))
                        .clicked()
                    {
                        actions.push(LibraryUiAction::ChangeColumns(-1));
                    }
                });
            });
        });

    if let Some((done, total)) = loudness_progress {
        let frac = if total > 0 {
            (done as f32 / total as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        Frame::new()
            .fill(Color32::from_rgba_unmultiplied(36, 33, 26, 220))
            .inner_margin(Margin::symmetric(10, 3))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let lbl = ui.label(
                        RichText::new(format!("{}: {done} / {total}", tr(lang, "Loudness scan")))
                            .size(11.5)
                            .color(Color32::from_rgb(245, 200, 96)),
                    );
                    lbl.on_hover_text(tr(
                        lang,
                        "Scanning EBU R 128 loudness in the background (cached automatically).",
                    ));
                    let bar_w = (ui.available_width().min(220.0)).max(60.0);
                    let (bar_rect, _) =
                        ui.allocate_exact_size(Vec2::new(bar_w, 7.0), Sense::hover());
                    ui.painter().rect_filled(
                        bar_rect,
                        CornerRadius::same(3),
                        Color32::from_rgb(22, 24, 29),
                    );
                    if frac > 0.0 {
                        let fill_rect = Rect::from_min_size(
                            bar_rect.min,
                            Vec2::new((bar_rect.width() * frac).max(4.0), bar_rect.height()),
                        );
                        ui.painter().rect_filled(
                            fill_rect,
                            CornerRadius::same(3),
                            Color32::from_rgb(255, 176, 0),
                        );
                    }
                });
            });
    }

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

    let grid_pad = 8.0;
    let avail_w = (grid_area_w - 20.0 - grid_pad * 2.0).max(200.0);
    let spacing = 12.0;
    let card_w = ((avail_w - spacing * (cols as f32 - 1.0)) / cols as f32).max(110.0);
    let card_pad = 8.0;
    let img_w = (card_w - card_pad * 2.0).max(80.0);
    let img_h = img_w * (280.0 / 440.0);
    let caption_h = 24.0;
    let card_h = card_pad + img_h + 4.0 + caption_h + card_pad * 0.5;
    let step_x = card_w + spacing;
    let step_y = card_h + spacing;

    // Advance drag state machine from pointer / keyboard input before rendering
    let pointer_pos = ui.input(|i| i.pointer.interact_pos());
    let primary_down = ui.input(|i| i.pointer.primary_down());
    let esc_pressed = ui.input(|i| i.key_pressed(Key::Escape));
    let secondary_pressed = ui.input(|i| i.pointer.secondary_pressed());

    if let Some(pending) = shelf_drag.pending.clone() {
        let valid_payload = match &pending.payload {
            DragPayload::LooseCassette(i) | DragPayload::FolderCassette { cassette_idx: i, .. } => {
                *i < cassettes.len()
            }
            DragPayload::Folder { folder_idx, .. } => *folder_idx < library.folders.len(),
        };
        if !primary_down || esc_pressed || secondary_pressed || !valid_payload {
            shelf_drag.pending = None;
        } else if let Some(pos) = pointer_pos {
            if (pos - pending.press_pos).length() >= DRAG_START_THRESHOLD_PX {
                shelf_drag.pending = None;
                shelf_drag.anim_pos.clear();
                for &(item, (r, c)) in &top_layout {
                    let key = anim_key_for_item(item, library);
                    shelf_drag
                        .anim_pos
                        .insert(key, Vec2::new(c as f32 * step_x, r as f32 * step_y));
                }
                shelf_drag.active = Some(ActiveDrag {
                    payload: pending.payload,
                    grab_offset: pending.grab_offset,
                    card_size: pending.card_size,
                    hover_target: None,
                });
            }
        }
    }

    if let Some(active) = shelf_drag.active.clone() {
        let valid_payload = match &active.payload {
            DragPayload::LooseCassette(i) | DragPayload::FolderCassette { cassette_idx: i, .. } => {
                *i < cassettes.len()
            }
            DragPayload::Folder { folder_idx, .. } => *folder_idx < library.folders.len(),
        };
        if esc_pressed || secondary_pressed || !valid_payload {
            shelf_drag.active = None;
            shelf_drag.just_ended = true;
        } else if !primary_down {
            // Commit the drop action!
            if let Some(target) = active.hover_target {
                match (active.payload, target) {
                    (DragPayload::LooseCassette(c_idx), HoverDropTarget::ShelfSlot { row, col }) => {
                        actions.push(LibraryUiAction::MoveShelfItem {
                            item: ShelfItem::Cassette(c_idx),
                            target_row: row,
                            target_col: col,
                        });
                    }
                    (
                        DragPayload::LooseCassette(c_idx),
                        HoverDropTarget::MergeIntoNewFolder { target_cassette },
                    ) if target_cassette != c_idx => {
                        actions.push(LibraryUiAction::CreateFolder {
                            target_cassette,
                            dragged_cassette: c_idx,
                        });
                    }
                    (
                        DragPayload::LooseCassette(c_idx),
                        HoverDropTarget::AddToExistingFolder { folder_id },
                    ) => {
                        actions.push(LibraryUiAction::AddToFolder {
                            cassette: c_idx,
                            folder_id,
                        });
                    }
                    (
                        DragPayload::Folder { folder_idx, .. },
                        HoverDropTarget::ShelfSlot { row, col },
                    ) => {
                        actions.push(LibraryUiAction::MoveShelfItem {
                            item: ShelfItem::Folder(folder_idx),
                            target_row: row,
                            target_col: col,
                        });
                    }
                    (
                        DragPayload::FolderCassette {
                            cassette_idx,
                            source_folder_id,
                            exited_folder: false,
                        },
                        HoverDropTarget::FolderInternalSlot { folder_id, slot },
                    ) if folder_id == source_folder_id => {
                        actions.push(LibraryUiAction::ReorderInFolder {
                            folder_id,
                            cassette: cassette_idx,
                            target_slot: slot,
                        });
                    }
                    (
                        DragPayload::FolderCassette {
                            cassette_idx,
                            exited_folder: true,
                            ..
                        },
                        HoverDropTarget::ShelfSlot { row, col },
                    ) => {
                        actions.push(LibraryUiAction::ExtractToShelf {
                            cassette: cassette_idx,
                            target_row: row,
                            target_col: col,
                        });
                    }
                    (
                        DragPayload::FolderCassette {
                            cassette_idx,
                            exited_folder: true,
                            ..
                        },
                        HoverDropTarget::MergeIntoNewFolder { target_cassette },
                    ) if target_cassette != cassette_idx => {
                        actions.push(LibraryUiAction::CreateFolder {
                            target_cassette,
                            dragged_cassette: cassette_idx,
                        });
                    }
                    (
                        DragPayload::FolderCassette {
                            cassette_idx,
                            source_folder_id,
                            exited_folder: true,
                        },
                        HoverDropTarget::AddToExistingFolder { folder_id },
                    ) if folder_id != source_folder_id => {
                        actions.push(LibraryUiAction::AddToFolder {
                            cassette: cassette_idx,
                            folder_id,
                        });
                    }
                    _ => {}
                }
            }
            shelf_drag.active = None;
            shelf_drag.just_ended = true;
        }
    }

    let is_dragging = shelf_drag.is_dragging();
    let is_dragging_on_shelf = shelf_drag.active.as_ref().is_some_and(|a| match a.payload {
        DragPayload::LooseCassette(_) | DragPayload::Folder { .. } => true,
        DragPayload::FolderCassette { exited_folder, .. } => exited_folder,
    });
    if is_dragging {
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        ui.ctx().request_repaint();
    }

    let max_occupied_row = if filtering {
        visible_indices.len().saturating_sub(1) / cols
    } else {
        top_positions.iter().map(|&(r, _)| r).max().unwrap_or(0)
    };
    let drop_tile_slot = if filtering {
        visible_indices.len()
    } else {
        top_positions
            .iter()
            .map(|&(r, c)| r * cols + c)
            .max()
            .map_or(0, |last| last + 1)
    };
    let drop_tile_pos = (drop_tile_slot / cols, drop_tile_slot % cols);
    let show_drop_tile = !filtering && !is_dragging_on_shelf;

    let total_rows = if is_dragging_on_shelf {
        max_occupied_row + 2
    } else if nav_count == 0 {
        1
    } else if show_drop_tile {
        max_occupied_row.max(drop_tile_pos.0) + 1
    } else {
        max_occupied_row + 1
    };

    let mut shelf_viewport_captured = Rect::NOTHING;

    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(grid_area_w, total_avail.y),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                let shelf_viewport = ui.available_rect_before_wrap();
                shelf_viewport_captured = shelf_viewport;
                let mut captured_canvas_left = shelf_viewport.left() + grid_pad;
                let mut captured_canvas_right = shelf_viewport.right() - grid_pad - 16.0;
                let top_bar_h = 46.0;

                ScrollArea::vertical()
                    .id_salt("cassette_shelf_scroll")
                    .drag_to_scroll(false)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        Frame::new()
                            .inner_margin(Margin::same(grid_pad as i8))
                            .show(ui, |ui| {
                                let canvas_w = cols as f32 * card_w
                                    + (cols.saturating_sub(1)) as f32 * spacing;
                                let canvas_h = total_rows as f32 * card_h
                                    + (total_rows.saturating_sub(1)) as f32 * spacing;
                                let (canvas_rect, _) = ui.allocate_exact_size(
                                    Vec2::new(canvas_w, canvas_h),
                                    Sense::hover(),
                                );
                                captured_canvas_left = canvas_rect.left();
                                captured_canvas_right = canvas_rect.right();

                                if filtering {
                                    // Flat filtered search results (including cassettes inside folders)
                                    for (slot_idx, &orig_idx) in visible_indices.iter().enumerate() {
                                        let r = slot_idx / cols;
                                        let c = slot_idx % cols;
                                        let card_rect = Rect::from_min_size(
                                            canvas_rect.min
                                                + Vec2::new(c as f32 * step_x, r as f32 * step_y),
                                            Vec2::new(card_w, card_h),
                                        );
                                        let cassette = &cassettes[orig_idx];
                                        let tex_id =
                                            gpu.thumbnail_for(render_state, orig_idx, cassette);
                                        let resp = ui.interact(
                                            card_rect,
                                            Id::new("shelf_filtered_card").with(orig_idx),
                                            Sense::click(),
                                        );
                                        let kb_selected = *selected_slot == Some(slot_idx);
                                        if kb_selected && kb_moved {
                                            ui.scroll_to_rect(card_rect, None);
                                        }
                                        let folder_badge = library.cassette_folder_name(orig_idx);
                                        paint_cassette_card(
                                            ui.painter(),
                                            card_rect,
                                            card_pad,
                                            img_w,
                                            img_h,
                                            tex_id,
                                            cassette,
                                            resp.hovered() || kb_selected,
                                            false,
                                            false,
                                            false,
                                            folder_badge,
                                            lang,
                                        );
                                        if resp.clicked() {
                                            *selected_slot = Some(slot_idx);
                                            actions.push(LibraryUiAction::SelectCassette(orig_idx));
                                        }
                                        attach_cassette_tooltip_and_menu(
                                            &resp,
                                            cassette,
                                            orig_idx,
                                            folder_badge,
                                            &mut actions,
                                            lang,
                                        );
                                    }
                                    return;
                                }

                                let top_bar_rect = Rect::from_min_max(
                                    Pos2::new(canvas_rect.left() - 4.0, shelf_viewport.top() + 2.0),
                                    Pos2::new(
                                        canvas_rect.right() + 4.0,
                                        shelf_viewport.top() + 2.0 + top_bar_h,
                                    ),
                                );

                                // Hit-test shelf hover target while dragging on the main shelf
                                if is_dragging_on_shelf {
                                    if let Some(active) = shelf_drag.active.as_mut() {
                                        if let Some(pos) = pointer_pos {
                                            let in_x_band = pos.x >= canvas_rect.left() - 28.0
                                                && pos.x <= canvas_rect.right() + 28.0;
                                            let col = (((pos.x - canvas_rect.left()
                                                + spacing * 0.5)
                                                / step_x)
                                                .floor()
                                                as isize)
                                                .clamp(0, cols as isize - 1)
                                                as usize;

                                            if in_x_band && pos.y <= top_bar_rect.bottom() {
                                                active.hover_target =
                                                    Some(HoverDropTarget::ShelfSlot {
                                                        row: -1,
                                                        col,
                                                    });
                                            } else if in_x_band
                                                && pos.y >= shelf_viewport.top()
                                                && pos.y <= shelf_viewport.bottom() + 24.0
                                            {
                                                let mut target: Option<HoverDropTarget> = None;

                                                // Center-zone folder merge/add hit test (ONLY when dragging a cassette — single level!)
                                                if !active.payload.is_folder() {
                                                    let drag_c = active.payload.cassette_idx();
                                                    for &(item, (r, c)) in &top_layout {
                                                        if item.cassette_eq(drag_c) {
                                                            continue;
                                                        }
                                                        let cell = Rect::from_min_size(
                                                            canvas_rect.min
                                                                + Vec2::new(
                                                                    c as f32 * step_x,
                                                                    r as f32 * step_y,
                                                                ),
                                                            Vec2::new(card_w, card_h),
                                                        );
                                                        match item {
                                                            ShelfItem::Cassette(target_c) => {
                                                                let center_zone = cell.shrink2(
                                                                    Vec2::new(
                                                                        card_w * 0.22,
                                                                        card_h * 0.16,
                                                                    ),
                                                                );
                                                                if center_zone.contains(pos) {
                                                                    target = Some(
                                                                        HoverDropTarget::MergeIntoNewFolder {
                                                                            target_cassette: target_c,
                                                                        },
                                                                    );
                                                                    break;
                                                                }
                                                            }
                                                            ShelfItem::Folder(target_f) => {
                                                                let center_zone = cell.shrink2(
                                                                    Vec2::new(
                                                                        card_w * 0.16,
                                                                        card_h * 0.12,
                                                                    ),
                                                                );
                                                                if center_zone.contains(pos) {
                                                                    if let Some(fo) =
                                                                        library.folders.get(target_f)
                                                                    {
                                                                        target = Some(
                                                                            HoverDropTarget::AddToExistingFolder {
                                                                                folder_id: fo.id.clone(),
                                                                            },
                                                                        );
                                                                        break;
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }

                                                if target.is_none() {
                                                    let row = (((pos.y - canvas_rect.top()
                                                        + spacing * 0.5)
                                                        / step_y)
                                                        .floor()
                                                        as i32)
                                                        .clamp(0, (max_occupied_row + 1) as i32);
                                                    target =
                                                        Some(HoverDropTarget::ShelfSlot { row, col });
                                                }
                                                active.hover_target = target;
                                            } else {
                                                active.hover_target = None;
                                            }

                                            // Smooth edge auto-scroll
                                            let dt = ui.input(|i| i.stable_dt).clamp(0.001, 0.05);
                                            let bottom_zone = shelf_viewport.bottom() - 52.0;
                                            let top_scroll_zone = top_bar_rect.bottom() + 44.0;
                                            if pos.y > bottom_zone
                                                && pos.y <= shelf_viewport.bottom() + 30.0
                                            {
                                                let factor =
                                                    ((pos.y - bottom_zone) / 52.0).clamp(0.2, 1.4);
                                                ui.scroll_with_delta(Vec2::new(
                                                    0.0,
                                                    -480.0 * factor * dt,
                                                ));
                                            } else if pos.y > top_bar_rect.bottom()
                                                && pos.y < top_scroll_zone
                                            {
                                                let factor = ((top_scroll_zone - pos.y) / 44.0)
                                                    .clamp(0.2, 1.2);
                                                ui.scroll_with_delta(Vec2::new(
                                                    0.0,
                                                    480.0 * factor * dt,
                                                ));
                                            }
                                        } else {
                                            active.hover_target = None;
                                        }
                                    }
                                }

                                // Compute live preview positions for top-level shelf items
                                let active_snapshot = shelf_drag.active.clone();
                                let dragged_top_slot = active_snapshot.as_ref().and_then(|a| {
                                    match a.payload {
                                        DragPayload::LooseCassette(c) => top_layout
                                            .iter()
                                            .position(|&(it, _)| it == ShelfItem::Cassette(c)),
                                        DragPayload::Folder { folder_idx, .. } => top_layout
                                            .iter()
                                            .position(|&(it, _)| it == ShelfItem::Folder(folder_idx)),
                                        DragPayload::FolderCassette { .. } => None,
                                    }
                                });

                                let preview_positions: Vec<(usize, usize)> = if let Some(ref a) =
                                    active_snapshot
                                {
                                    match (&a.payload, &a.hover_target) {
                                        (
                                            DragPayload::LooseCassette(_)
                                            | DragPayload::Folder { .. },
                                            Some(HoverDropTarget::ShelfSlot { row, col }),
                                        ) => {
                                            if let Some(d_slot) = dragged_top_slot {
                                                CassetteLibrary::simulate_shelf_move(
                                                    &top_positions,
                                                    d_slot,
                                                    *row,
                                                    *col,
                                                    cols,
                                                    false,
                                                )
                                            } else {
                                                top_positions.clone()
                                            }
                                        }
                                        (
                                            DragPayload::FolderCassette {
                                                source_folder_id,
                                                exited_folder: true,
                                                ..
                                            },
                                            Some(HoverDropTarget::ShelfSlot { row, col }),
                                        ) => {
                                            let only_member = library
                                                .folder_cassettes(source_folder_id)
                                                .len()
                                                <= 1;
                                            if only_member {
                                                if let Some((f_idx, _)) =
                                                    library.folder_by_id(source_folder_id)
                                                {
                                                    if let Some(f_slot) = top_layout
                                                        .iter()
                                                        .position(|&(it, _)| {
                                                            it == ShelfItem::Folder(f_idx)
                                                        })
                                                    {
                                                        CassetteLibrary::simulate_shelf_move(
                                                            &top_positions,
                                                            f_slot,
                                                            *row,
                                                            *col,
                                                            cols,
                                                            false,
                                                        )
                                                    } else {
                                                        CassetteLibrary::simulate_shelf_insert(
                                                            &top_positions,
                                                            *row,
                                                            *col,
                                                            cols,
                                                            false,
                                                        )
                                                        .0
                                                    }
                                                } else {
                                                    top_positions.clone()
                                                }
                                            } else {
                                                CassetteLibrary::simulate_shelf_insert(
                                                    &top_positions,
                                                    *row,
                                                    *col,
                                                    cols,
                                                    false,
                                                )
                                                .0
                                            }
                                        }
                                        // Folder merge / add-to-folder: keep all cards steady so target does NOT dodge!
                                        _ => top_positions.clone(),
                                    }
                                } else {
                                    top_positions.clone()
                                };

                                // Update smooth per-item animation positions
                                let dt = ui.input(|i| i.stable_dt).clamp(0.001, 0.05);
                                let lerp_alpha = 1.0 - (-18.0 * dt).exp();
                                let mut any_animating = false;
                                if is_dragging_on_shelf || !shelf_drag.anim_pos.is_empty() {
                                    for (slot_i, &(item, _)) in top_layout.iter().enumerate() {
                                        if dragged_top_slot == Some(slot_i) {
                                            continue;
                                        }
                                        let key = anim_key_for_item(item, library);
                                        let (pr, pc) = preview_positions[slot_i];
                                        let target =
                                            Vec2::new(pc as f32 * step_x, pr as f32 * step_y);
                                        let cur = shelf_drag.anim_pos.entry(key).or_insert(target);
                                        let diff = target - *cur;
                                        if diff.length() > 0.45 {
                                            *cur += diff * lerp_alpha;
                                            any_animating = true;
                                        } else {
                                            *cur = target;
                                        }
                                    }
                                    if any_animating {
                                        ui.ctx().request_repaint();
                                    } else if !is_dragging_on_shelf {
                                        shelf_drag.anim_pos.clear();
                                    }
                                }

                                // Draw subtle empty slot outlines & amber target cell while dragging on shelf
                                if is_dragging_on_shelf {
                                    let active_slot_target = active_snapshot
                                        .as_ref()
                                        .and_then(|a| match a.hover_target {
                                            Some(HoverDropTarget::ShelfSlot { row, col }) => {
                                                Some((row, col))
                                            }
                                            _ => None,
                                        });
                                    for r in 0..total_rows {
                                        for c in 0..cols {
                                            let cell_rect = Rect::from_min_size(
                                                canvas_rect.min
                                                    + Vec2::new(
                                                        c as f32 * step_x,
                                                        r as f32 * step_y,
                                                    ),
                                                Vec2::new(card_w, card_h),
                                            );
                                            let is_bottom_new_row = r == max_occupied_row + 1;
                                            let is_target =
                                                active_slot_target == Some((r as i32, c));

                                            if is_target {
                                                ui.painter().rect_filled(
                                                    cell_rect,
                                                    CornerRadius::same(10),
                                                    Color32::from_rgba_unmultiplied(
                                                        255, 176, 0, 34,
                                                    ),
                                                );
                                                ui.painter().rect_stroke(
                                                    cell_rect,
                                                    CornerRadius::same(10),
                                                    Stroke::new(
                                                        2.4_f32,
                                                        Color32::from_rgb(255, 190, 50),
                                                    ),
                                                    StrokeKind::Inside,
                                                );
                                                if is_bottom_new_row {
                                                    ui.painter().text(
                                                        cell_rect.center(),
                                                        Align2::CENTER_CENTER,
                                                        format!(
                                                            "▼  {}",
                                                            tr(lang, "New bottom row")
                                                        ),
                                                        FontId::proportional(13.0),
                                                        Color32::from_rgb(255, 212, 110),
                                                    );
                                                }
                                            } else {
                                                let fill_alpha =
                                                    if is_bottom_new_row { 22 } else { 14 };
                                                let stroke_col = if is_bottom_new_row {
                                                    Color32::from_rgba_unmultiplied(
                                                        120, 130, 148, 70,
                                                    )
                                                } else {
                                                    Color32::from_rgba_unmultiplied(
                                                        110, 118, 132, 42,
                                                    )
                                                };
                                                ui.painter().rect_filled(
                                                    cell_rect.shrink(2.0),
                                                    CornerRadius::same(10),
                                                    Color32::from_rgba_unmultiplied(
                                                        18, 20, 25, fill_alpha,
                                                    ),
                                                );
                                                ui.painter().rect_stroke(
                                                    cell_rect.shrink(2.0),
                                                    CornerRadius::same(10),
                                                    Stroke::new(1.0_f32, stroke_col),
                                                    StrokeKind::Inside,
                                                );
                                            }
                                        }
                                    }
                                }

                                // Draw all top-level items (loose cassettes & single-level folders)
                                for (slot_idx, &(item, base_pos)) in top_layout.iter().enumerate() {
                                    if dragged_top_slot == Some(slot_idx) {
                                        continue;
                                    }
                                    // Hide a 1-cassette folder if its sole cassette is currently being dragged out on the shelf
                                    if let (
                                        ShelfItem::Folder(f_idx),
                                        Some(ActiveDrag {
                                            payload:
                                                DragPayload::FolderCassette {
                                                    source_folder_id,
                                                    exited_folder: true,
                                                    ..
                                                },
                                            ..
                                        }),
                                    ) = (item, &active_snapshot)
                                    {
                                        if library.folders[f_idx].id == *source_folder_id
                                            && library.folder_cassettes(source_folder_id).len() <= 1
                                        {
                                            continue;
                                        }
                                    }

                                    let key = anim_key_for_item(item, library);
                                    let rest_pos = preview_positions[slot_idx];
                                    let local_pos = shelf_drag
                                        .anim_pos
                                        .get(&key)
                                        .copied()
                                        .unwrap_or_else(|| {
                                            Vec2::new(
                                                rest_pos.1 as f32 * step_x,
                                                rest_pos.0 as f32 * step_y,
                                            )
                                        });
                                    let card_rect = Rect::from_min_size(
                                        canvas_rect.min + local_pos,
                                        Vec2::new(card_w, card_h),
                                    );
                                    let displaced =
                                        is_dragging_on_shelf && preview_positions[slot_idx] != base_pos;
                                    let kb_selected = !is_dragging
                                        && !modal_open
                                        && *selected_slot == Some(slot_idx);
                                    if kb_selected && kb_moved {
                                        ui.scroll_to_rect(card_rect, None);
                                    }

                                    match item {
                                        ShelfItem::Cassette(orig_idx) => {
                                            let cassette = &cassettes[orig_idx];
                                            let tex_id = gpu.thumbnail_for(
                                                render_state,
                                                orig_idx,
                                                cassette,
                                            );
                                            let card_id =
                                                Id::new("shelf_cassette_card").with(orig_idx);
                                            let sense = if modal_open || is_dragging {
                                                Sense::hover()
                                            } else {
                                                Sense::click_and_drag()
                                            };
                                            let resp = ui.interact(card_rect, card_id, sense);

                                            if !modal_open
                                                && !external_files_hovered
                                                && !is_dragging
                                                && shelf_drag.pending.is_none()
                                                && resp.is_pointer_button_down_on()
                                                && ui.input(|i| i.pointer.primary_pressed())
                                            {
                                                if let Some(pos) = pointer_pos {
                                                    shelf_drag.pending = Some(PendingDrag {
                                                        payload: DragPayload::LooseCassette(
                                                            orig_idx,
                                                        ),
                                                        press_pos: pos,
                                                        grab_offset: pos - card_rect.min,
                                                        card_size: Vec2::new(card_w, card_h),
                                                    });
                                                }
                                            }

                                            let merge_hovered = matches!(
                                                active_snapshot.as_ref().and_then(|a| a.hover_target.as_ref()),
                                                Some(HoverDropTarget::MergeIntoNewFolder { target_cassette })
                                                    if *target_cassette == orig_idx
                                            );
                                            let highlighted = !is_dragging
                                                && !modal_open
                                                && (resp.hovered() || kb_selected);

                                            paint_cassette_card(
                                                ui.painter(),
                                                card_rect,
                                                card_pad,
                                                img_w,
                                                img_h,
                                                tex_id,
                                                cassette,
                                                highlighted,
                                                displaced,
                                                false,
                                                merge_hovered,
                                                None,
                                                lang,
                                            );

                                            if !modal_open
                                                && !is_dragging
                                                && !shelf_drag.just_ended
                                                && resp.clicked()
                                            {
                                                *selected_slot = Some(slot_idx);
                                                actions.push(LibraryUiAction::SelectCassette(
                                                    orig_idx,
                                                ));
                                            }
                                            if !modal_open && !is_dragging {
                                                attach_cassette_tooltip_and_menu(
                                                    &resp,
                                                    cassette,
                                                    orig_idx,
                                                    None,
                                                    &mut actions,
                                                    lang,
                                                );
                                            }
                                        }
                                        ShelfItem::Folder(f_idx) => {
                                            let folder = &library.folders[f_idx];
                                            let members = library.folder_cassettes(&folder.id);
                                            let mut mini_thumbs = Vec::with_capacity(4);
                                            for &m_idx in members.iter().take(4) {
                                                let tid = gpu.thumbnail_for(
                                                    render_state,
                                                    m_idx,
                                                    &cassettes[m_idx],
                                                );
                                                mini_thumbs.push(tid);
                                            }
                                            let card_id =
                                                Id::new("shelf_folder_card").with(&folder.id);
                                            let sense = if modal_open || is_dragging {
                                                Sense::hover()
                                            } else {
                                                Sense::click_and_drag()
                                            };
                                            let resp = ui.interact(card_rect, card_id, sense);

                                            if !modal_open
                                                && !external_files_hovered
                                                && !is_dragging
                                                && shelf_drag.pending.is_none()
                                                && resp.is_pointer_button_down_on()
                                                && ui.input(|i| i.pointer.primary_pressed())
                                            {
                                                if let Some(pos) = pointer_pos {
                                                    shelf_drag.pending = Some(PendingDrag {
                                                        payload: DragPayload::Folder {
                                                            folder_idx: f_idx,
                                                            folder_id: folder.id.clone(),
                                                        },
                                                        press_pos: pos,
                                                        grab_offset: pos - card_rect.min,
                                                        card_size: Vec2::new(card_w, card_h),
                                                    });
                                                }
                                            }

                                            let add_hovered = matches!(
                                                active_snapshot.as_ref().and_then(|a| a.hover_target.as_ref()),
                                                Some(HoverDropTarget::AddToExistingFolder { folder_id })
                                                    if folder_id == &folder.id
                                            );
                                            let highlighted = !is_dragging
                                                && !modal_open
                                                && (resp.hovered() || kb_selected);

                                            paint_folder_card(
                                                ui.painter(),
                                                card_rect,
                                                card_pad,
                                                img_w,
                                                img_h,
                                                folder,
                                                &mini_thumbs,
                                                members.len(),
                                                highlighted,
                                                displaced,
                                                false,
                                                add_hovered,
                                                lang,
                                            );

                                            if !modal_open
                                                && !is_dragging
                                                && !shelf_drag.just_ended
                                                && resp.clicked()
                                            {
                                                *selected_slot = Some(slot_idx);
                                                shelf_drag.open_folder(folder, false);
                                            }
                                            if !modal_open && !is_dragging {
                                                let unit = if members.len() == 1 {
                                                    tr(lang, "cassette")
                                                } else {
                                                    tr(lang, "cassettes")
                                                };
                                                let tip = format!(
                                                    "{} ({} {unit})",
                                                    folder.name,
                                                    members.len()
                                                );
                                                resp.clone().on_hover_text(tip);
                                                resp.context_menu(|ui| {
                                                    if ui.button(tr(lang, "Open folder")).clicked() {
                                                        shelf_drag.open_folder(folder, false);
                                                        ui.close_menu();
                                                    }
                                                    if ui
                                                        .button(tr(lang, "Rename folder..."))
                                                        .clicked()
                                                    {
                                                        shelf_drag.open_folder(folder, true);
                                                        ui.close_menu();
                                                    }
                                                    ui.separator();
                                                    if ui
                                                        .button(tr(lang, "Ungroup folder"))
                                                        .clicked()
                                                    {
                                                        actions.push(
                                                            LibraryUiAction::UngroupFolder(
                                                                folder.id.clone(),
                                                            ),
                                                        );
                                                        ui.close_menu();
                                                    }
                                                });
                                            }
                                        }
                                    }
                                }

                                // "+ Drag music files" tile (hidden while dragging on shelf)
                                if show_drop_tile {
                                    let tile_rect = Rect::from_min_size(
                                        canvas_rect.min
                                            + Vec2::new(
                                                drop_tile_pos.1 as f32 * step_x,
                                                drop_tile_pos.0 as f32 * step_y,
                                            ),
                                        Vec2::new(card_w, card_h),
                                    );
                                    let resp = ui.interact(
                                        tile_rect,
                                        Id::new("shelf_add_files_tile"),
                                        if modal_open {
                                            Sense::hover()
                                        } else {
                                            Sense::click()
                                        },
                                    );
                                    let inner = tile_rect.shrink(4.0);
                                    let border_col = if !modal_open && resp.hovered() {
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
                                    let text_box = inner.shrink(10.0);
                                    let clipped = ui.painter().with_clip_rect(text_box);
                                    let mut job = egui::text::LayoutJob::default();
                                    job.halign = egui::Align::Center;
                                    job.wrap.max_width = text_box.width().max(60.0);
                                    job.append(
                                        &format!("+  {}\n", tr(lang, "Drag music files")),
                                        0.0,
                                        egui::TextFormat {
                                            font_id: FontId::proportional(
                                                (card_w * 0.058).clamp(11.0, 14.5),
                                            ),
                                            color: Color32::from_rgb(218, 222, 230),
                                            ..Default::default()
                                        },
                                    );
                                    job.append(
                                        tr(lang, "to create a new cassette."),
                                        0.0,
                                        egui::TextFormat {
                                            font_id: FontId::proportional(
                                                (card_w * 0.050).clamp(10.0, 12.5),
                                            ),
                                            color: Color32::from_rgb(152, 158, 170),
                                            ..Default::default()
                                        },
                                    );
                                    let galley = ui.fonts(|f| f.layout_job(job));
                                    let text_pos = Pos2::new(
                                        text_box.center().x,
                                        (text_box.center().y - galley.size().y * 0.5)
                                            .max(text_box.top()),
                                    );
                                    clipped.galley(text_pos, galley, Color32::WHITE);
                                    if !modal_open && resp.clicked() {
                                        actions.push(LibraryUiAction::OpenAddFilesDialog);
                                    }
                                    if !modal_open {
                                        resp.on_hover_text(
                                            "Click to browse audio files, or drag & drop files, folders, or playlists anywhere in the window",
                                        );
                                    }
                                }
                            });
                    });

                // Floating Top Drop Bar while dragging on the main shelf
                if is_dragging_on_shelf {
                    if let Some(active) = shelf_drag.active.clone() {
                        let fg = ui.ctx().layer_painter(LayerId::new(
                            Order::Foreground,
                            Id::new("shelf_drag_top_bar"),
                        ));
                        let bar_rect = Rect::from_min_max(
                            Pos2::new(captured_canvas_left - 4.0, shelf_viewport.top() + 2.0),
                            Pos2::new(
                                captured_canvas_right + 4.0,
                                shelf_viewport.top() + 2.0 + top_bar_h,
                            ),
                        );
                        let any_top_hovered = matches!(
                            active.hover_target,
                            Some(HoverDropTarget::ShelfSlot { row: -1, .. })
                        );
                        fg.rect_filled(
                            bar_rect,
                            CornerRadius::same(9),
                            Color32::from_rgba_unmultiplied(
                                18,
                                20,
                                26,
                                if any_top_hovered { 238 } else { 215 },
                            ),
                        );
                        fg.rect_stroke(
                            bar_rect,
                            CornerRadius::same(9),
                            Stroke::new(
                                if any_top_hovered { 1.8_f32 } else { 1.2_f32 },
                                if any_top_hovered {
                                    Color32::from_rgb(255, 186, 56)
                                } else {
                                    Color32::from_rgb(94, 102, 118)
                                },
                            ),
                            StrokeKind::Inside,
                        );
                        for c in 0..cols {
                            let slot_rect = Rect::from_min_max(
                                Pos2::new(
                                    captured_canvas_left + c as f32 * step_x,
                                    bar_rect.top() + 5.0,
                                ),
                                Pos2::new(
                                    captured_canvas_left + c as f32 * step_x + card_w,
                                    bar_rect.bottom() - 5.0,
                                ),
                            );
                            let hovered_col = active.hover_target
                                == Some(HoverDropTarget::ShelfSlot { row: -1, col: c });
                            fg.rect_filled(
                                slot_rect,
                                CornerRadius::same(6),
                                if hovered_col {
                                    Color32::from_rgba_unmultiplied(255, 176, 0, 72)
                                } else {
                                    Color32::from_rgba_unmultiplied(255, 255, 255, 10)
                                },
                            );
                            fg.rect_stroke(
                                slot_rect,
                                CornerRadius::same(6),
                                Stroke::new(
                                    if hovered_col { 2.0_f32 } else { 1.0_f32 },
                                    if hovered_col {
                                        Color32::from_rgb(255, 205, 86)
                                    } else {
                                        Color32::from_rgba_unmultiplied(130, 140, 158, 90)
                                    },
                                ),
                                StrokeKind::Inside,
                            );
                            let label = if hovered_col {
                                format!("▲  {}", tr(lang, "New top row"))
                            } else if cols <= 5 || c == 0 {
                                format!("▲ {}", c + 1)
                            } else {
                                format!("{}", c + 1)
                            };
                            fg.with_clip_rect(slot_rect.shrink(4.0)).text(
                                slot_rect.center(),
                                Align2::CENTER_CENTER,
                                label,
                                FontId::proportional(if hovered_col { 12.5 } else { 11.0 }),
                                if hovered_col {
                                    Color32::from_rgb(255, 232, 160)
                                } else {
                                    Color32::from_rgb(160, 168, 182)
                                },
                            );
                        }
                    }
                }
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
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .small_button("X")
                                            .on_hover_text(tr(lang, "Close"))
                                            .clicked()
                                        {
                                            *show_list_panel = false;
                                        }
                                    },
                                );
                            });
                            ui.separator();

                            ScrollArea::vertical()
                                .id_salt("cassette_names_list_scroll")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    for (pos, &orig_idx) in visible_indices.iter().enumerate() {
                                        let cassette = &cassettes[orig_idx];
                                        let raw_title = cassette.display_name();
                                        let base_title = if raw_title.is_empty() {
                                            "Untitled Mixtape"
                                        } else {
                                            raw_title
                                        };
                                        let folder_name = library.cassette_folder_name(orig_idx);
                                        let display = match folder_name {
                                            Some(fnm) => format!("{base_title}  [{fnm}]"),
                                            None => base_title.to_string(),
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
                                            Pos2::new(
                                                (row_rect.right() - 6.0).max(text_left + 16.0),
                                                row_rect.bottom(),
                                            ),
                                        );
                                        ui.painter().with_clip_rect(clip).text(
                                            Pos2::new(text_left, row_rect.center().y),
                                            Align2::LEFT_CENTER,
                                            &display,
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
                                        resp.clone().on_hover_text(&display);
                                        resp.context_menu(|ui| {
                                            if ui.button(tr(lang, "Edit case design...")).clicked() {
                                                actions.push(LibraryUiAction::EditDesign(orig_idx));
                                                ui.close_menu();
                                            }
                                            if ui.button(tr(lang, "Edit content...")).clicked() {
                                                actions.push(LibraryUiAction::EditContent(orig_idx));
                                                ui.close_menu();
                                            }
                                            if folder_name.is_some()
                                                && ui
                                                    .button(tr(lang, "Remove from folder"))
                                                    .clicked()
                                            {
                                                actions.push(LibraryUiAction::RemoveFromFolder(
                                                    orig_idx,
                                                ));
                                                ui.close_menu();
                                            }
                                            ui.separator();
                                            if ui.button(tr(lang, "Delete")).clicked() {
                                                actions
                                                    .push(LibraryUiAction::DeleteCassette(orig_idx));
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

    // iPhone-style Open Folder Glass Overlay Modal
    if let Some(open_fid) = shelf_drag.open_folder_id.clone() {
        if let Some((_, folder)) = library.folder_by_id(&open_fid) {
            show_open_folder_modal(
                ui.ctx(),
                shelf_viewport_captured,
                render_state,
                gpu,
                library,
                folder,
                shelf_drag,
                pointer_pos,
                &mut actions,
                lang,
            );
        }
    }

    // Lifted Floating Ghost Card on Tooltip layer (always above shelf & open folder modal) while dragging
    if let (Some(active), Some(pos)) = (shelf_drag.active.clone(), pointer_pos) {
        let fg = ui.ctx().layer_painter(LayerId::new(
            Order::Tooltip,
            Id::new("shelf_drag_ghost_card"),
        ));
        let lift_scale = 1.04_f32;
        let base_size = active.card_size;
        let base_min = pos - active.grab_offset;
        let center = base_min + base_size * 0.5;
        let ghost_rect = Rect::from_center_size(center, base_size * lift_scale);
        let g_pad = card_pad * lift_scale;
        let g_img_w = (ghost_rect.width() - g_pad * 2.0).max(60.0);
        let g_img_h = g_img_w * (280.0 / 440.0);

        fg.rect_filled(
            ghost_rect.translate(Vec2::new(8.0, 12.0)),
            CornerRadius::same(12),
            Color32::from_rgba_unmultiplied(0, 0, 0, 135),
        );

        match &active.payload {
            DragPayload::LooseCassette(c_idx)
            | DragPayload::FolderCassette {
                cassette_idx: c_idx,
                ..
            } => {
                if let Some(cassette) = cassettes.get(*c_idx) {
                    let tex_id = gpu.thumbnail_for(render_state, *c_idx, cassette);
                    paint_cassette_card(
                        &fg,
                        ghost_rect,
                        g_pad,
                        g_img_w,
                        g_img_h,
                        tex_id,
                        cassette,
                        true,
                        false,
                        true,
                        false,
                        None,
                        lang,
                    );
                }
            }
            DragPayload::Folder { folder_idx, .. } => {
                if let Some(folder) = library.folders.get(*folder_idx) {
                    let members = library.folder_cassettes(&folder.id);
                    let mut mini_thumbs = Vec::with_capacity(4);
                    for &m_idx in members.iter().take(4) {
                        mini_thumbs.push(gpu.thumbnail_for(render_state, m_idx, &cassettes[m_idx]));
                    }
                    paint_folder_card(
                        &fg,
                        ghost_rect,
                        g_pad,
                        g_img_w,
                        g_img_h,
                        folder,
                        &mini_thumbs,
                        members.len(),
                        true,
                        false,
                        true,
                        false,
                        lang,
                    );
                }
            }
        }
    }

    actions
}

#[allow(clippy::too_many_arguments)]
fn show_open_folder_modal(
    ctx: &egui::Context,
    shelf_viewport: Rect,
    render_state: &egui_wgpu::RenderState,
    gpu: &mut GpuCassetteBridge,
    library: &CassetteLibrary,
    folder: &ShelfFolder,
    shelf_drag: &mut ShelfDragState,
    pointer_pos: Option<Pos2>,
    actions: &mut Vec<LibraryUiAction>,
    lang: Language,
) {
    let screen = ctx.screen_rect();
    let anchor_rect = if shelf_viewport.width() > 200.0 && shelf_viewport.height() > 160.0 {
        shelf_viewport
    } else {
        screen
    };

    let folder_id = folder.id.clone();
    let folder_name_current = folder.name.clone();
    let members = library.folder_cassettes(&folder_id);

    let modal_w = (anchor_rect.width() * 0.72).clamp(380.0, 780.0);
    let inner_cols = if modal_w >= 620.0 { 4 } else { 3 };
    let inner_pad = 16.0;
    let spacing = 12.0;
    let avail_grid_w = (modal_w - inner_pad * 2.0 - 20.0).max(260.0);
    let f_card_w = ((avail_grid_w - spacing * (inner_cols as f32 - 1.0)) / inner_cols as f32).max(110.0);
    let f_card_pad = 7.0;
    let f_img_w = (f_card_w - f_card_pad * 2.0).max(70.0);
    let f_img_h = f_img_w * (280.0 / 440.0);
    let f_card_h = f_card_pad + f_img_h + 4.0 + 22.0 + f_card_pad * 0.5;
    let f_rows = members.len().div_ceil(inner_cols).max(1);
    let desired_grid_h = f_rows as f32 * f_card_h + f_rows.saturating_sub(1) as f32 * spacing + 16.0;
    let max_grid_h = (anchor_rect.height() * 0.62).max(180.0);
    let grid_h = desired_grid_h.min(max_grid_h);
    let modal_h = (grid_h + 106.0).min(anchor_rect.height() * 0.86);
    let modal_rect = Rect::from_center_size(anchor_rect.center(), Vec2::new(modal_w, modal_h));

    let mut close_modal = false;

    // Dimmed backdrop scrim STRICTLY OUTSIDE `modal_rect` (4 non-overlapping strips),
    // so it never darkens or intercepts clicks inside the open folder panel.
    let scrim_col = Color32::from_rgba_unmultiplied(8, 10, 15, 165);
    let scrim_strips = [
        // Top strip
        Rect::from_min_max(screen.min, Pos2::new(screen.right(), modal_rect.top())),
        // Bottom strip
        Rect::from_min_max(Pos2::new(screen.left(), modal_rect.bottom()), screen.max),
        // Left strip
        Rect::from_min_max(
            Pos2::new(screen.left(), modal_rect.top()),
            Pos2::new(modal_rect.left(), modal_rect.bottom()),
        ),
        // Right strip
        Rect::from_min_max(
            Pos2::new(modal_rect.right(), modal_rect.top()),
            Pos2::new(screen.right(), modal_rect.bottom()),
        ),
    ];
    for (idx, strip) in scrim_strips.into_iter().enumerate() {
        if strip.width() > 0.5 && strip.height() > 0.5 {
            Area::new(Id::new("folder_modal_scrim_strip").with(idx))
                .order(Order::Middle)
                .movable(false)
                .fixed_pos(strip.min)
                .show(ctx, |ui| {
                    let (r, resp) = ui.allocate_exact_size(strip.size(), Sense::click());
                    ui.painter().rect_filled(r, CornerRadius::ZERO, scrim_col);
                    if resp.clicked() && !shelf_drag.is_dragging() {
                        close_modal = true;
                    }
                });
        }
    }

    if !shelf_drag.is_dragging() && ctx.input(|i| i.key_pressed(Key::Escape)) {
        close_modal = true;
    }

    // Check if an active folder-cassette drag has exited the modal -> auto-close folder & hand off to shelf!
    if let Some(active) = shelf_drag.active.as_mut() {
        if let DragPayload::FolderCassette {
            ref source_folder_id,
            ref mut exited_folder,
            ..
        } = active.payload
        {
            if source_folder_id == &folder_id && !*exited_folder {
                if let Some(pos) = pointer_pos {
                    if !modal_rect.expand(14.0).contains(pos) {
                        *exited_folder = true;
                        active.hover_target = None;
                        shelf_drag.close_folder();
                        ctx.request_repaint();
                        return;
                    }
                }
            }
        }
    }

    Area::new(Id::new("folder_modal_panel"))
        .order(Order::Middle)
        .movable(false)
        .fixed_pos(modal_rect.min)
        .show(ctx, |ui| {
            Frame::new()
                .fill(Color32::from_rgba_unmultiplied(28, 32, 40, 248))
                .stroke(Stroke::new(1.6_f32, Color32::from_rgb(108, 118, 138)))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::same(inner_pad as i8))
                .show(ui, |ui| {
                    ui.set_width(modal_w - inner_pad * 2.0);
                    ui.set_height(modal_h - inner_pad * 2.0);

                    // Header: vector folder icon + inline editable folder name + count + Ungroup + Close
                    ui.horizontal(|ui| {
                        let (icon_rect, _) =
                            ui.allocate_exact_size(Vec2::new(26.0, 22.0), Sense::hover());
                        paint_mini_folder_icon(
                            ui.painter(),
                            icon_rect,
                            Color32::from_rgb(255, 188, 64),
                        );

                        let title_resp = ui.add(
                            TextEdit::singleline(&mut shelf_drag.folder_name_draft)
                                .font(FontId::proportional(18.0))
                                .desired_width((modal_w - 290.0).clamp(150.0, 360.0))
                                .hint_text(tr(lang, "New Folder")),
                        );
                        if shelf_drag.focus_folder_rename {
                            title_resp.request_focus();
                            // Select all characters so user can type immediately
                            if let Some(mut state) =
                                egui::TextEdit::load_state(ui.ctx(), title_resp.id)
                            {
                                let len = shelf_drag.folder_name_draft.chars().count();
                                state.cursor.set_char_range(Some(
                                    egui::text::CCursorRange::two(
                                        egui::text::CCursor::new(0),
                                        egui::text::CCursor::new(len),
                                    ),
                                ));
                                state.store(ui.ctx(), title_resp.id);
                            }
                            shelf_drag.focus_folder_rename = false;
                        }
                        if (title_resp.lost_focus()
                            || ui.input(|i| i.key_pressed(Key::Enter) && title_resp.has_focus()))
                            && shelf_drag.folder_name_draft.trim() != folder_name_current
                        {
                            actions.push(LibraryUiAction::RenameFolder {
                                folder_id: folder_id.clone(),
                                new_name: shelf_drag.folder_name_draft.clone(),
                            });
                        }

                        ui.label(
                            RichText::new(format!("({})", members.len()))
                                .size(13.0)
                                .color(Color32::from_rgb(156, 164, 178)),
                        );

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .button("X")
                                .on_hover_text(tr(lang, "Close"))
                                .clicked()
                            {
                                close_modal = true;
                            }
                            if !library.folder_is_sorted(&folder_id)
                                && ui
                                    .button(tr(lang, "Sort"))
                                    .on_hover_text(tr(lang, "Sort cassettes alphabetically"))
                                    .clicked()
                            {
                                actions.push(LibraryUiAction::SortFolder(folder_id.clone()));
                            }
                        });
                    });

                    ui.add_space(6.0);
                    ui.separator();
                    ui.add_space(8.0);

                    // Member cassettes grid
                    let active_internal_drag = shelf_drag.active.as_ref().and_then(|a| {
                        match &a.payload {
                            DragPayload::FolderCassette {
                                cassette_idx,
                                source_folder_id,
                                exited_folder: false,
                            } if source_folder_id == &folder_id => Some(*cassette_idx),
                            _ => None,
                        }
                    });

                    let step_x = f_card_w + spacing;
                    let step_y = f_card_h + spacing;

                    ScrollArea::vertical()
                        .id_salt(Id::new("folder_modal_scroll").with(&folder_id))
                        .drag_to_scroll(false)
                        .max_height(grid_h)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let canvas_w = inner_cols as f32 * f_card_w
                                + (inner_cols.saturating_sub(1)) as f32 * spacing;
                            let canvas_h = f_rows as f32 * f_card_h
                                + (f_rows.saturating_sub(1)) as f32 * spacing;
                            let (canvas_rect, _) = ui.allocate_exact_size(
                                Vec2::new(canvas_w, canvas_h),
                                Sense::hover(),
                            );

                            // Update hover slot if reordering inside the folder
                            let mut hovered_slot: Option<usize> = None;
                            if active_internal_drag.is_some() {
                                if let Some(pos) = pointer_pos {
                                    if modal_rect.contains(pos) {
                                        let col = (((pos.x - canvas_rect.left() + spacing * 0.5)
                                            / step_x)
                                            .floor()
                                            as isize)
                                            .clamp(0, inner_cols as isize - 1)
                                            as usize;
                                        let row = (((pos.y - canvas_rect.top() + spacing * 0.5)
                                            / step_y)
                                            .floor()
                                            as isize)
                                            .clamp(0, f_rows as isize - 1)
                                            as usize;
                                        let slot =
                                            (row * inner_cols + col).min(members.len().saturating_sub(1));
                                        hovered_slot = Some(slot);
                                        if let Some(active) = shelf_drag.active.as_mut() {
                                            active.hover_target =
                                                Some(HoverDropTarget::FolderInternalSlot {
                                                    folder_id: folder_id.clone(),
                                                    slot,
                                                });
                                        }
                                    }
                                }
                            }

                            for (slot_i, &c_idx) in members.iter().enumerate() {
                                let r = slot_i / inner_cols;
                                let c = slot_i % inner_cols;
                                let card_rect = Rect::from_min_size(
                                    canvas_rect.min
                                        + Vec2::new(c as f32 * step_x, r as f32 * step_y),
                                    Vec2::new(f_card_w, f_card_h),
                                );

                                if active_internal_drag == Some(c_idx) {
                                    ui.painter().rect_filled(
                                        card_rect.shrink(3.0),
                                        CornerRadius::same(10),
                                        Color32::from_rgba_unmultiplied(255, 176, 0, 20),
                                    );
                                    ui.painter().rect_stroke(
                                        card_rect.shrink(3.0),
                                        CornerRadius::same(10),
                                        Stroke::new(
                                            1.4_f32,
                                            Color32::from_rgba_unmultiplied(255, 186, 60, 120),
                                        ),
                                        StrokeKind::Inside,
                                    );
                                    continue;
                                }

                                let cassette = &library.cassettes[c_idx];
                                let tex_id = gpu.thumbnail_for(render_state, c_idx, cassette);
                                let resp = ui.interact(
                                    card_rect,
                                    Id::new("folder_member_card").with(c_idx),
                                    Sense::click_and_drag(),
                                );

                                if !shelf_drag.is_dragging()
                                    && shelf_drag.pending.is_none()
                                    && resp.is_pointer_button_down_on()
                                    && ui.input(|i| i.pointer.primary_pressed())
                                {
                                    if let Some(pos) = pointer_pos {
                                        shelf_drag.pending = Some(PendingDrag {
                                            payload: DragPayload::FolderCassette {
                                                cassette_idx: c_idx,
                                                source_folder_id: folder_id.clone(),
                                                exited_folder: false,
                                            },
                                            press_pos: pos,
                                            grab_offset: pos - card_rect.min,
                                            card_size: Vec2::new(f_card_w, f_card_h),
                                        });
                                    }
                                }

                                let is_drop_slot = hovered_slot == Some(slot_i);
                                paint_cassette_card(
                                    ui.painter(),
                                    card_rect,
                                    f_card_pad,
                                    f_img_w,
                                    f_img_h,
                                    tex_id,
                                    cassette,
                                    (!shelf_drag.is_dragging() && resp.hovered()) || is_drop_slot,
                                    false,
                                    false,
                                    false,
                                    None,
                                    lang,
                                );

                                if !shelf_drag.is_dragging()
                                    && !shelf_drag.just_ended
                                    && resp.clicked()
                                {
                                    actions.push(LibraryUiAction::SelectCassette(c_idx));
                                }

                                if !shelf_drag.is_dragging() {
                                    attach_cassette_tooltip_and_menu(
                                        &resp,
                                        cassette,
                                        c_idx,
                                        Some(&folder_name_current),
                                        actions,
                                        lang,
                                    );
                                }
                            }
                        });

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(tr(
                                lang,
                                "Drag a cassette outside to move it back to the shelf",
                            ))
                            .size(11.5)
                            .color(Color32::from_rgb(138, 146, 162)),
                        );
                    });
                });
        });

    if close_modal {
        if shelf_drag.folder_name_draft.trim() != folder_name_current {
            actions.push(LibraryUiAction::RenameFolder {
                folder_id,
                new_name: shelf_drag.folder_name_draft.clone(),
            });
        }
        shelf_drag.close_folder();
    }
}

fn attach_cassette_tooltip_and_menu(
    resp: &egui::Response,
    cassette: &Cassette,
    orig_idx: usize,
    folder_name: Option<&str>,
    actions: &mut Vec<LibraryUiAction>,
    lang: Language,
) {
    let tip = match folder_name {
        Some(fnm) => format!(
            "[{}]\nA: {}\nB: {}",
            fnm, cassette.side_a.header_line, cassette.side_b.header_line
        ),
        None => format!(
            "A: {}\nB: {}",
            cassette.side_a.header_line, cassette.side_b.header_line
        ),
    };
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
        if folder_name.is_some() && ui.button(tr(lang, "Remove from folder")).clicked() {
            actions.push(LibraryUiAction::RemoveFromFolder(orig_idx));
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
}

#[allow(clippy::too_many_arguments)]
fn paint_cassette_card(
    painter: &egui::Painter,
    card_rect: Rect,
    card_pad: f32,
    img_w: f32,
    img_h: f32,
    tex_id: egui::TextureId,
    cassette: &Cassette,
    highlighted: bool,
    displaced: bool,
    floating: bool,
    merge_hovered: bool,
    folder_badge: Option<&str>,
    lang: Language,
) {
    let img_rect = Rect::from_min_size(
        Pos2::new(card_rect.left() + card_pad, card_rect.top() + card_pad),
        Vec2::new(img_w, img_h),
    );
    let caption_rect = Rect::from_min_max(
        Pos2::new(card_rect.left() + card_pad, img_rect.bottom() + 4.0),
        Pos2::new(card_rect.right() - card_pad, card_rect.bottom() - 3.0),
    );

    if merge_hovered {
        // iPhone-style expanding folder bubble preview around target cassette
        let bubble = card_rect.expand(3.0);
        painter.rect_filled(
            bubble,
            CornerRadius::same(14),
            Color32::from_rgba_unmultiplied(64, 78, 102, 165),
        );
        painter.rect_stroke(
            bubble,
            CornerRadius::same(14),
            Stroke::new(2.4_f32, Color32::from_rgb(255, 198, 68)),
            StrokeKind::Inside,
        );
    } else if floating {
        painter.rect_filled(
            card_rect,
            CornerRadius::same(10),
            Color32::from_rgba_unmultiplied(36, 39, 48, 240),
        );
        painter.rect_stroke(
            card_rect,
            CornerRadius::same(10),
            Stroke::new(2.2_f32, Color32::from_rgb(255, 192, 64)),
            StrokeKind::Inside,
        );
    } else if highlighted {
        painter.rect_filled(
            card_rect,
            CornerRadius::same(10),
            Color32::from_rgba_unmultiplied(255, 190, 70, 28),
        );
        painter.rect_stroke(
            card_rect,
            CornerRadius::same(10),
            Stroke::new(2.0_f32, Color32::from_rgb(255, 176, 0)),
            StrokeKind::Inside,
        );
    } else if displaced {
        painter.rect_filled(
            card_rect,
            CornerRadius::same(10),
            Color32::from_rgba_unmultiplied(90, 170, 255, 22),
        );
        painter.rect_stroke(
            card_rect,
            CornerRadius::same(10),
            Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(120, 196, 255, 155)),
            StrokeKind::Inside,
        );
    } else {
        painter.rect_filled(
            card_rect,
            CornerRadius::same(10),
            Color32::from_rgba_unmultiplied(255, 255, 255, 5),
        );
    }

    if !floating {
        painter.rect_filled(
            img_rect.shrink(4.0).translate(Vec2::new(3.0, 5.0)),
            CornerRadius::same(8),
            Color32::from_rgba_unmultiplied(0, 0, 0, 72),
        );
    }

    let tint = if floating {
        Color32::from_rgba_unmultiplied(255, 255, 255, 242)
    } else {
        Color32::WHITE
    };
    painter.image(
        tex_id,
        img_rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        tint,
    );

    // Subtle folder tag pill on filtered search results
    if let Some(fnm) = folder_badge {
        let tag_text = truncate_title(fnm, 16);
        let pill_w = (tag_text.chars().count() as f32 * 6.5 + 14.0).min(img_w - 8.0);
        let pill = Rect::from_min_size(
            Pos2::new(img_rect.left() + 4.0, img_rect.top() + 4.0),
            Vec2::new(pill_w, 17.0),
        );
        painter.rect_filled(
            pill,
            CornerRadius::same(5),
            Color32::from_rgba_unmultiplied(22, 26, 34, 215),
        );
        painter.rect_stroke(
            pill,
            CornerRadius::same(5),
            Stroke::new(1.0_f32, Color32::from_rgb(255, 186, 60)),
            StrokeKind::Inside,
        );
        painter.with_clip_rect(pill.shrink(2.0)).text(
            pill.center(),
            Align2::CENTER_CENTER,
            tag_text,
            FontId::proportional(10.5),
            Color32::from_rgb(255, 214, 120),
        );
    }

    // "+ New Folder" badge when merging a dragged cassette onto this cassette
    if merge_hovered {
        let badge_w = (img_w * 0.78).clamp(108.0, 170.0);
        let badge_rect = Rect::from_center_size(img_rect.center(), Vec2::new(badge_w, 28.0));
        painter.rect_filled(
            badge_rect,
            CornerRadius::same(8),
            Color32::from_rgba_unmultiplied(18, 22, 28, 232),
        );
        painter.rect_stroke(
            badge_rect,
            CornerRadius::same(8),
            Stroke::new(1.5_f32, Color32::from_rgb(255, 196, 64)),
            StrokeKind::Inside,
        );
        let icon_rect = Rect::from_min_size(
            Pos2::new(badge_rect.left() + 8.0, badge_rect.center().y - 6.5),
            Vec2::new(15.0, 13.0),
        );
        paint_mini_folder_icon(painter, icon_rect, Color32::from_rgb(255, 192, 64));
        painter.text(
            Pos2::new(icon_rect.right() + 7.0, badge_rect.center().y),
            Align2::LEFT_CENTER,
            format!("+ {}", tr(lang, "New Folder")),
            FontId::proportional(12.0),
            Color32::from_rgb(255, 232, 165),
        );
    }

    let raw_title = cassette.display_name();
    let title = if raw_title.is_empty() {
        "Untitled Mixtape"
    } else {
        raw_title
    };
    let max_chars = ((img_w / 7.2) as usize).max(10);
    let fitted = truncate_title(title, max_chars);
    let cap_painter = painter.with_clip_rect(caption_rect);
    cap_painter.text(
        caption_rect.center(),
        Align2::CENTER_CENTER,
        fitted,
        FontId::proportional(12.0),
        if highlighted || floating || merge_hovered {
            Color32::from_rgb(255, 212, 110)
        } else if displaced {
            Color32::from_rgb(175, 220, 255)
        } else {
            Color32::from_rgb(206, 210, 218)
        },
    );
}

#[allow(clippy::too_many_arguments)]
fn paint_folder_card(
    painter: &egui::Painter,
    card_rect: Rect,
    card_pad: f32,
    img_w: f32,
    img_h: f32,
    folder: &ShelfFolder,
    mini_thumbs: &[egui::TextureId],
    member_count: usize,
    highlighted: bool,
    displaced: bool,
    floating: bool,
    add_hovered: bool,
    lang: Language,
) {
    let img_rect = Rect::from_min_size(
        Pos2::new(card_rect.left() + card_pad, card_rect.top() + card_pad),
        Vec2::new(img_w, img_h),
    );
    let caption_rect = Rect::from_min_max(
        Pos2::new(card_rect.left() + card_pad, img_rect.bottom() + 4.0),
        Pos2::new(card_rect.right() - card_pad, card_rect.bottom() - 3.0),
    );

    if add_hovered {
        let bubble = card_rect.expand(3.0);
        painter.rect_filled(
            bubble,
            CornerRadius::same(14),
            Color32::from_rgba_unmultiplied(255, 184, 52, 42),
        );
        painter.rect_stroke(
            bubble,
            CornerRadius::same(14),
            Stroke::new(2.4_f32, Color32::from_rgb(255, 198, 68)),
            StrokeKind::Inside,
        );
    } else if floating {
        painter.rect_filled(
            card_rect,
            CornerRadius::same(10),
            Color32::from_rgba_unmultiplied(36, 39, 48, 240),
        );
        painter.rect_stroke(
            card_rect,
            CornerRadius::same(10),
            Stroke::new(2.2_f32, Color32::from_rgb(255, 192, 64)),
            StrokeKind::Inside,
        );
    } else if highlighted {
        painter.rect_filled(
            card_rect,
            CornerRadius::same(10),
            Color32::from_rgba_unmultiplied(255, 190, 70, 28),
        );
        painter.rect_stroke(
            card_rect,
            CornerRadius::same(10),
            Stroke::new(2.0_f32, Color32::from_rgb(255, 176, 0)),
            StrokeKind::Inside,
        );
    } else if displaced {
        painter.rect_filled(
            card_rect,
            CornerRadius::same(10),
            Color32::from_rgba_unmultiplied(90, 170, 255, 22),
        );
        painter.rect_stroke(
            card_rect,
            CornerRadius::same(10),
            Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(120, 196, 255, 155)),
            StrokeKind::Inside,
        );
    } else {
        painter.rect_filled(
            card_rect,
            CornerRadius::same(10),
            Color32::from_rgba_unmultiplied(255, 255, 255, 5),
        );
    }

    // Folder tab + frosted dark-glass iOS container inside img_rect
    let tab_h = (img_h * 0.085).clamp(7.0, 12.0);
    let tab_w = img_w * 0.34;
    let body_rect = Rect::from_min_max(
        Pos2::new(img_rect.left() + 2.0, img_rect.top() + tab_h * 0.65),
        Pos2::new(img_rect.right() - 2.0, img_rect.bottom() - 2.0),
    );
    let tab_rect = Rect::from_min_size(
        Pos2::new(body_rect.left() + 6.0, img_rect.top() + 1.0),
        Vec2::new(tab_w, tab_h + 4.0),
    );

    if !floating {
        painter.rect_filled(
            body_rect.translate(Vec2::new(3.0, 5.0)),
            CornerRadius::same(12),
            Color32::from_rgba_unmultiplied(0, 0, 0, 82),
        );
    }

    let glass_fill = if add_hovered {
        Color32::from_rgba_unmultiplied(68, 76, 94, 238)
    } else {
        Color32::from_rgba_unmultiplied(44, 50, 62, 228)
    };
    let glass_stroke = if add_hovered {
        Color32::from_rgb(255, 198, 68)
    } else if highlighted {
        Color32::from_rgba_unmultiplied(255, 196, 86, 180)
    } else {
        Color32::from_rgba_unmultiplied(146, 158, 182, 92)
    };

    painter.rect_filled(
        tab_rect,
        CornerRadius {
            nw: 6,
            ne: 6,
            sw: 0,
            se: 0,
        },
        Color32::from_rgba_unmultiplied(64, 72, 88, 225),
    );
    painter.rect_filled(body_rect, CornerRadius::same(12), glass_fill);
    painter.rect_stroke(
        body_rect,
        CornerRadius::same(12),
        Stroke::new(1.3_f32, glass_stroke),
        StrokeKind::Inside,
    );

    // 2x2 miniature cassette thumbnail grid inside folder body
    let inner = body_rect.shrink(7.0);
    let gap = 5.0;
    let cell_w = ((inner.width() - gap) * 0.5).max(16.0);
    let cell_h = ((inner.height() - gap) * 0.5).max(12.0);
    let aspect = 440.0 / 280.0;
    let (thumb_w, thumb_h) = if cell_w / cell_h > aspect {
        (cell_h * aspect, cell_h)
    } else {
        (cell_w, cell_w / aspect)
    };

    for (idx, &tid) in mini_thumbs.iter().take(4).enumerate() {
        let mr = idx / 2;
        let mc = idx % 2;
        let cell_center = Pos2::new(
            inner.left() + mc as f32 * (cell_w + gap) + cell_w * 0.5,
            inner.top() + mr as f32 * (cell_h + gap) + cell_h * 0.5,
        );
        let mini_rect = Rect::from_center_size(cell_center, Vec2::new(thumb_w, thumb_h));
        painter.rect_filled(
            mini_rect.translate(Vec2::new(1.5, 2.0)),
            CornerRadius::same(3),
            Color32::from_rgba_unmultiplied(0, 0, 0, 75),
        );
        painter.image(
            tid,
            mini_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }

    // Count badge pill in bottom-right corner
    let count_str = format!("{member_count}");
    let badge_w = if member_count >= 10 { 26.0 } else { 20.0 };
    let count_rect = Rect::from_min_size(
        Pos2::new(body_rect.right() - badge_w - 5.0, body_rect.bottom() - 21.0),
        Vec2::new(badge_w, 16.0),
    );
    painter.rect_filled(
        count_rect,
        CornerRadius::same(8),
        Color32::from_rgba_unmultiplied(16, 19, 25, 220),
    );
    painter.rect_stroke(
        count_rect,
        CornerRadius::same(8),
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 190, 70, 170)),
        StrokeKind::Inside,
    );
    painter.text(
        count_rect.center(),
        Align2::CENTER_CENTER,
        count_str,
        FontId::monospace(10.5),
        Color32::from_rgb(255, 212, 118),
    );

    // "+ Add to <Folder>" overlay pill when hovering a dragged cassette over this folder
    if add_hovered {
        let label = format!("+ {} {}", tr(lang, "Add to"), truncate_title(&folder.name, 14));
        let pill_w = (img_w * 0.86).clamp(112.0, 185.0);
        let pill = Rect::from_center_size(body_rect.center(), Vec2::new(pill_w, 26.0));
        painter.rect_filled(
            pill,
            CornerRadius::same(8),
            Color32::from_rgba_unmultiplied(18, 22, 28, 236),
        );
        painter.rect_stroke(
            pill,
            CornerRadius::same(8),
            Stroke::new(1.5_f32, Color32::from_rgb(255, 196, 64)),
            StrokeKind::Inside,
        );
        painter.with_clip_rect(pill.shrink(4.0)).text(
            pill.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(11.5),
            Color32::from_rgb(255, 232, 165),
        );
    }

    // Folder title caption below icon
    let max_chars = ((img_w / 7.2) as usize).max(10);
    let fitted = truncate_title(&folder.name, max_chars);
    let cap_painter = painter.with_clip_rect(caption_rect);
    cap_painter.text(
        caption_rect.center(),
        Align2::CENTER_CENTER,
        fitted,
        FontId::proportional(12.5),
        if highlighted || floating || add_hovered {
            Color32::from_rgb(255, 214, 118)
        } else if displaced {
            Color32::from_rgb(175, 220, 255)
        } else {
            Color32::from_rgb(224, 228, 238)
        },
    );
}

/// Draws a crisp vector folder icon (tab + body) without relying on emoji glyphs.
fn paint_mini_folder_icon(painter: &egui::Painter, rect: Rect, color: Color32) {
    let tab_h = (rect.height() * 0.28).max(3.0);
    let tab_w = rect.width() * 0.45;
    let tab = Rect::from_min_size(rect.min, Vec2::new(tab_w, tab_h + 2.0));
    let body = Rect::from_min_max(
        Pos2::new(rect.left(), rect.top() + tab_h),
        rect.max,
    );
    painter.rect_filled(
        tab,
        CornerRadius {
            nw: 2,
            ne: 2,
            sw: 0,
            se: 0,
        },
        color,
    );
    painter.rect_filled(body, CornerRadius::same(3), color);
    // Subtle dark crease line along top of folder flap
    painter.line_segment(
        [
            Pos2::new(body.left() + 1.0, body.top() + 1.0),
            Pos2::new(body.right() - 1.0, body.top() + 1.0),
        ],
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0, 0, 0, 55)),
    );
}

trait ShelfItemExt {
    fn cassette_eq(&self, c: Option<usize>) -> bool;
}

impl ShelfItemExt for ShelfItem {
    fn cassette_eq(&self, c: Option<usize>) -> bool {
        matches!((*self, c), (ShelfItem::Cassette(a), Some(b)) if a == b)
    }
}

fn anim_key_for_item(item: ShelfItem, library: &CassetteLibrary) -> AnimKey {
    match item {
        ShelfItem::Cassette(i) => AnimKey::Cassette(i),
        ShelfItem::Folder(f) => AnimKey::Folder(
            library
                .folders
                .get(f)
                .map_or_else(|| format!("f-{f}"), |fo| fo.id.clone()),
        ),
    }
}

fn navigate_vertical(positions: &[(usize, usize)], current: usize, dir: i32) -> usize {
    let Some(&(cur_r, cur_c)) = positions.get(current) else {
        return current;
    };
    let mut best: Option<(usize, usize, usize)> = None;
    for (idx, &(r, c)) in positions.iter().enumerate() {
        let valid = if dir > 0 { r > cur_r } else { r < cur_r };
        if !valid {
            continue;
        }
        let row_dist = r.abs_diff(cur_r);
        let col_dist = c.abs_diff(cur_c);
        let key = (row_dist, col_dist, idx);
        if best.is_none_or(|b| key < b) {
            best = Some(key);
        }
    }
    best.map_or(current, |(_, _, idx)| idx)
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
