use crate::ui::gpu_bridge::GpuCassetteBridge;
use crp_core::i18n::{Language, tr};
use crp_core::model::{Cassette, CassetteDesign, RgbColor, Side};
use egui::{Color32, ComboBox, Pos2, Rect, RichText, Sense, Ui};
use std::f32::consts::{PI, TAU};
use std::time::Instant;

struct EditorRotAnim {
    start_yaw: f32,
    start_pitch: f32,
    target_yaw: f32,
    target_pitch: f32,
    started_at: Instant,
    duration: f32,
}

pub struct DesignEditorState {
    pub cassette_index: usize,
    pub yaw: f32,
    pub pitch: f32,
    anim: Option<EditorRotAnim>,
}

impl DesignEditorState {
    pub fn new(cassette_index: usize, side: Side) -> Self {
        Self {
            cassette_index,
            yaw: if side == Side::A { 0.0 } else { PI },
            pitch: 0.0,
            anim: None,
        }
    }

    /// Smoothly rotates the 3D cassette so the requested side faces straight forward.
    pub fn rotate_to_side(&mut self, side: Side) {
        let target_base = if side == Side::A { 0.0 } else { PI };
        let cur = self.yaw.rem_euclid(TAU);
        let mut delta = (target_base - cur).rem_euclid(TAU);
        if delta > PI + 0.001 {
            delta -= TAU;
        }
        // Keep full 180° flips rotating smoothly left-to-right (+PI)
        if (delta.abs() - PI).abs() < 0.01 {
            delta = PI;
        }
        let dist = delta.abs().max(self.pitch.abs());
        if dist < 0.002 {
            self.yaw = target_base;
            self.pitch = 0.0;
            self.anim = None;
            return;
        }
        self.yaw = cur;
        let duration = (0.22 + (dist / PI) * 0.28).clamp(0.22, 0.52);
        self.anim = Some(EditorRotAnim {
            start_yaw: cur,
            start_pitch: self.pitch,
            target_yaw: cur + delta,
            target_pitch: 0.0,
            started_at: Instant::now(),
            duration,
        });
    }

    fn step_anim(&mut self) -> bool {
        let Some(ref anim) = self.anim else {
            return false;
        };
        let t = (anim.started_at.elapsed().as_secs_f32() / anim.duration).clamp(0.0, 1.0);
        let ease = if t < 0.5 {
            4.0 * t * t * t
        } else {
            1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
        };
        self.yaw = anim.start_yaw + (anim.target_yaw - anim.start_yaw) * ease;
        self.pitch = anim.start_pitch + (anim.target_pitch - anim.start_pitch) * ease;
        if t >= 1.0 {
            self.yaw = anim.target_yaw.rem_euclid(TAU);
            if (self.yaw - TAU).abs() < 0.001 {
                self.yaw = 0.0;
            }
            self.pitch = anim.target_pitch;
            self.anim = None;
            false
        } else {
            true
        }
    }
}

pub enum DesignEditorAction {
    Changed,
    ExportObj,
    Return,
}

pub fn show_design_editor(
    ui: &mut Ui,
    render_state: &egui_wgpu::RenderState,
    gpu: &mut GpuCassetteBridge,
    editor: &mut DesignEditorState,
    cassette: &mut Cassette,
    lang: Language,
) -> Vec<DesignEditorAction> {
    let mut actions = Vec::new();
    let mut changed = false;

    ui.horizontal(|ui| {
        if ui.button(format!("< {}", tr(lang, "Return"))).clicked() {
            actions.push(DesignEditorAction::Return);
        }
        ui.separator();
        ui.label(
            RichText::new(format!("Design Editor — {}", cassette.display_name()))
                .strong()
                .size(16.0),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button(tr(lang, "Export 3D OBJ...")).clicked() {
                actions.push(DesignEditorAction::ExportObj);
            }
            if ui.button(tr(lang, "Side B")).clicked() {
                editor.rotate_to_side(Side::B);
            }
            if ui.button(tr(lang, "Side A")).clicked() {
                editor.rotate_to_side(Side::A);
            }
        });
    });
    ui.separator();

    let avail = ui.available_size();
    let controls_w = 380.0f32.min(avail.x * 0.45);
    let preview_w = (avail.x - controls_w - 16.0).max(240.0);
    let preview_h = (avail.y - 12.0).max(220.0);

    if editor.step_anim() {
        ui.ctx().request_repaint();
    }

    ui.horizontal_top(|ui| {
        // Left: Interactive 3D Orbit GPU Preview inside framed well
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(preview_w, preview_h), Sense::click_and_drag());
        if resp.dragged() {
            editor.anim = None;
            let delta = resp.drag_delta();
            editor.yaw += delta.x * 0.012;
            editor.pitch = (editor.pitch + delta.y * 0.010).clamp(-1.15, 1.15);
        }
        if resp.double_clicked() {
            let cur = editor.yaw.rem_euclid(TAU);
            let facing_b = cur > PI * 0.5 && cur < PI * 1.5;
            editor.rotate_to_side(if facing_b { Side::B } else { Side::A });
        }

        ui.painter().rect_filled(
            rect,
            egui::CornerRadius::same(8),
            Color32::from_rgb(18, 20, 24),
        );
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(8),
            egui::Stroke::new(1.5_f32, Color32::from_rgb(52, 56, 64)),
            egui::StrokeKind::Inside,
        );

        let inner_rect = rect.shrink(10.0);
        let dpr = ui.ctx().pixels_per_point();
        let tex_id = gpu.render_editor_view(
            render_state,
            editor.cassette_index,
            cassette,
            (inner_rect.width().max(64.0) * dpr).round() as u32,
            (inner_rect.height().max(48.0) * dpr).round() as u32,
            editor.yaw,
            editor.pitch,
        );
        ui.painter().image(
            tex_id,
            inner_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        resp.on_hover_text("Drag to orbit in 3D • Double-click to reset view");

        ui.add_space(10.0);

        // Right: Design Properties Panel with clean scroll & margin
        egui::ScrollArea::vertical()
            .id_salt("design_props_scroll")
            .show(ui, |ui| {
                ui.set_width((controls_w - 8.0).max(200.0));
            egui::Grid::new("design_props_grid")
                .num_columns(2)
                .spacing([10.0, 10.0])
                .show(ui, |ui| {
                    ui.label(tr(lang, "Design:"));
                    ui.horizontal(|ui| {
                        ComboBox::from_id_salt("design_preset_combo")
                            .width(155.0)
                            .selected_text(cassette.design.design.java_name())
                            .show_ui(ui, |ui| {
                                for &d in CassetteDesign::ALL {
                                    if ui
                                        .selectable_value(&mut cassette.design.design, d, d.java_name())
                                        .clicked()
                                    {
                                        // Reset custom translucency override so the newly selected design uses its native shell style
                                        cassette.design.case_translucency = None;
                                        changed = true;
                                    }
                                }
                            });
                        if ui
                            .button(tr(lang, "Randomize"))
                            .on_hover_text(tr(lang, "Randomize design and colors"))
                            .clicked()
                        {
                            cassette.design = cassette.design.randomize_different();
                            changed = true;
                        }
                    });
                    ui.end_row();

                    ui.label(tr(lang, "Case color:"));
                    ui.horizontal(|ui| {
                        if color_picker(ui, &mut cassette.design.case_color) {
                            changed = true;
                        }
                        ui.add_space(6.0);
                        ui.label(tr(lang, "Translucency:"));
                        let mut pct = (cassette.design.effective_translucency() * 100.0).round() as u8;
                        let slider = egui::Slider::new(&mut pct, 0..=100)
                            .suffix("%")
                            .clamping(egui::SliderClamping::Always);
                        if ui
                            .add_sized([92.0, 20.0], slider)
                            .on_hover_text(tr(lang, "Shell translucency (0% opaque - 100% clear)"))
                            .changed()
                        {
                            cassette.design.case_translucency = Some(pct as f32 / 100.0);
                            changed = true;
                        }
                    });
                    ui.end_row();

                    if cassette.design.label_colors.len() < 2 {
                        let first = cassette.design.label_color(0);
                        cassette.design.label_colors.resize(2, first);
                    }
                    ui.label(tr(lang, "Label color:"));
                    ui.horizontal(|ui| {
                        if color_picker(ui, &mut cassette.design.label_colors[0]) {
                            changed = true;
                        }
                        if cassette.design.design.num_label_colors() > 1
                            && color_picker(ui, &mut cassette.design.label_colors[1])
                        {
                            changed = true;
                        }
                    });
                    ui.end_row();

                    ui.label(tr(lang, "Text color:"));
                    if color_picker(ui, &mut cassette.design.text_color) {
                        changed = true;
                    }
                    ui.end_row();

                    ui.label(tr(lang, "Spool color:"));
                    if color_picker(ui, &mut cassette.design.spool_color) {
                        changed = true;
                    }
                    ui.end_row();

                    let families: Vec<String> = gpu.label_baker.font_families().to_vec();
                    ui.label(tr(lang, "Header font:"));
                    ComboBox::from_id_salt("header_font_combo")
                        .width(175.0)
                        .selected_text(&cassette.design.header_font_family)
                        .show_ui(ui, |ui| {
                            for f in &families {
                                if ui
                                    .selectable_value(&mut cassette.design.header_font_family, f.clone(), f)
                                    .clicked()
                                {
                                    changed = true;
                                }
                            }
                        });
                    ui.end_row();

                    ui.label(tr(lang, "Text font:"));
                    ComboBox::from_id_salt("body_font_combo")
                        .width(175.0)
                        .selected_text(&cassette.design.body_text_font_family)
                        .show_ui(ui, |ui| {
                            for f in &families {
                                if ui
                                    .selectable_value(&mut cassette.design.body_text_font_family, f.clone(), f)
                                    .clicked()
                                {
                                    changed = true;
                                }
                            }
                        });
                    ui.end_row();
                });
        });
    });

    if changed {
        gpu.invalidate_cassette(editor.cassette_index);
        actions.push(DesignEditorAction::Changed);
    }

    actions
}

fn color_picker(ui: &mut Ui, col: &mut RgbColor) -> bool {
    let mut c32 = Color32::from_rgb(col.r, col.g, col.b);
    if ui.color_edit_button_srgba(&mut c32).changed() {
        *col = RgbColor::new(c32.r(), c32.g(), c32.b());
        true
    } else {
        false
    }
}
