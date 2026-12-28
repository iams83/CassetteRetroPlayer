use crp_core::model::{Cassette, Side};
use crp_render3d::{
    CassetteGpuRenderer, CassetteMesh, GpuCassetteAsset, LabelBaker, RenderTarget,
};
use egui::TextureId;
use std::collections::HashMap;
use std::f32::consts::PI;

struct SlotRender {
    target: RenderTarget,
    tex_id: TextureId,
}

struct CachedThumb {
    slot: SlotRender,
    signature: u64,
}

struct CachedAsset {
    mesh: CassetteMesh,
    gpu: GpuCassetteAsset,
    signature: u64,
    last_progress_q: i32,
}

/// Bridges `crp-render3d` (`wgpu`) with `eframe`/`egui_wgpu` for zero-copy GPU rendering
/// of the live player cassette, the 3D design editor orbit preview, and shelf thumbnails.
pub struct GpuCassetteBridge {
    renderer: CassetteGpuRenderer,
    pub label_baker: LabelBaker,
    player_slot: Option<SlotRender>,
    editor_slot: Option<SlotRender>,
    assets: HashMap<usize, CachedAsset>,
    thumbs: HashMap<usize, CachedThumb>,
}

impl GpuCassetteBridge {
    pub fn new(render_state: &egui_wgpu::RenderState) -> Self {
        let renderer = CassetteGpuRenderer::new(&render_state.device, &render_state.queue);
        Self {
            renderer,
            label_baker: LabelBaker::new(),
            player_slot: None,
            editor_slot: None,
            assets: HashMap::new(),
            thumbs: HashMap::new(),
        }
    }

    pub fn invalidate_cassette(&mut self, index: usize) {
        self.assets.remove(&index);
        self.thumbs.remove(&index);
    }

    pub fn invalidate_all(&mut self, render_state: &egui_wgpu::RenderState) {
        self.assets.clear();
        let mut r = render_state.renderer.write();
        for (_, thumb) in self.thumbs.drain() {
            r.free_texture(&thumb.slot.tex_id);
        }
    }

    /// Remaps cached GPU assets and shelf thumbnails after `library.cassettes` is reordered,
    /// where `new_to_old[new_idx] = old_idx`. Keeps all thumbnails in VRAM with zero re-renders.
    pub fn apply_permutation(&mut self, new_to_old: &[usize]) {
        let mut old_assets = std::mem::take(&mut self.assets);
        let mut old_thumbs = std::mem::take(&mut self.thumbs);
        for (new_idx, &old_idx) in new_to_old.iter().enumerate() {
            if let Some(a) = old_assets.remove(&old_idx) {
                self.assets.insert(new_idx, a);
            }
            if let Some(t) = old_thumbs.remove(&old_idx) {
                self.thumbs.insert(new_idx, t);
            }
        }
    }

    fn ensure_asset(
        &mut self,
        render_state: &egui_wgpu::RenderState,
        index: usize,
        cassette: &Cassette,
    ) -> &GpuCassetteAsset {
        let sig = cassette_visual_signature(cassette);
        let prog = cassette.physical_progress_side_a();
        let prog_q = (prog * 120.0).round() as i32;

        let needs_rebuild = match self.assets.get(&index) {
            Some(a) => a.signature != sig || a.last_progress_q != prog_q,
            None => true,
        };

        if needs_rebuild {
            // Bound cached full-resolution 3x GPU assets so huge libraries keep VRAM footprint lean
            if !self.assets.contains_key(&index) && self.assets.len() >= 12 {
                if let Some(&evict_key) = self.assets.keys().find(|&&k| k != index) {
                    self.assets.remove(&evict_key);
                }
            }
            let mins = cassette.tape_length_minutes();
            let label_a = self.label_baker.bake_label(&cassette.design, &cassette.side_a, mins);
            let label_b = self.label_baker.bake_label(&cassette.design, &cassette.side_b, mins);
            let mesh = CassetteMesh::build(&cassette.design, prog);
            let gpu = self.renderer.upload_cassette(
                &render_state.device,
                &render_state.queue,
                &mesh,
                &label_a,
                &label_b,
            );
            self.assets.insert(
                index,
                CachedAsset {
                    mesh,
                    gpu,
                    signature: sig,
                    last_progress_q: prog_q,
                },
            );
        }

        &self.assets.get(&index).unwrap().gpu
    }

    /// Renders the active cassette in `PlayerView` at arbitrary yaw/pitch/spool_angle into a GPU texture.
    #[allow(clippy::too_many_arguments)]
    pub fn render_player_view(
        &mut self,
        render_state: &egui_wgpu::RenderState,
        index: usize,
        cassette: &Cassette,
        width: u32,
        height: u32,
        yaw_rad: f32,
        pitch_rad: f32,
        spool_angle_rad: f32,
    ) -> TextureId {
        let max_dim = render_state.device.limits().max_texture_dimension_2d.min(2560);
        let (w, h) = fit_render_dimensions(width, height, max_dim);
        ensure_slot(&mut self.player_slot, render_state, w, h);
        self.ensure_asset(render_state, index, cassette);
        let asset = &self.assets.get(&index).unwrap().gpu;
        let slot = self.player_slot.as_ref().unwrap();
        self.renderer.render(
            &render_state.device,
            &render_state.queue,
            &slot.target,
            asset,
            yaw_rad,
            pitch_rad,
            spool_angle_rad,
        );
        slot.tex_id
    }

    /// Renders the interactive 3D orbit preview in `DesignEditorView`.
    #[allow(clippy::too_many_arguments)]
    pub fn render_editor_view(
        &mut self,
        render_state: &egui_wgpu::RenderState,
        index: usize,
        cassette: &Cassette,
        width: u32,
        height: u32,
        yaw_rad: f32,
        pitch_rad: f32,
    ) -> TextureId {
        let max_dim = render_state.device.limits().max_texture_dimension_2d.min(2560);
        let (w, h) = fit_render_dimensions(width, height, max_dim);
        ensure_slot(&mut self.editor_slot, render_state, w, h);
        self.ensure_asset(render_state, index, cassette);
        let asset = &self.assets.get(&index).unwrap().gpu;
        let slot = self.editor_slot.as_ref().unwrap();
        self.renderer.render(
            &render_state.device,
            &render_state.queue,
            &slot.target,
            asset,
            yaw_rad,
            pitch_rad,
            0.0,
        );
        slot.tex_id
    }

    /// Returns a cached GPU thumbnail texture for a cassette on the shelf (re-renders only on change).
    pub fn thumbnail_for(
        &mut self,
        render_state: &egui_wgpu::RenderState,
        index: usize,
        cassette: &Cassette,
    ) -> TextureId {
        let sig = cassette_visual_signature(cassette) ^ ((cassette.current_side as u64) << 56);
        let needs_render = match self.thumbs.get(&index) {
            Some(t) => t.signature != sig,
            None => true,
        };

        if needs_render {
            let (tw, th) = (880u32, 560u32);
            self.ensure_asset(render_state, index, cassette);
            let asset = &self.assets.get(&index).unwrap().gpu;
            let yaw = match cassette.current_side {
                Side::A => 0.0,
                Side::B => PI,
            };

            if let Some(existing) = self.thumbs.get_mut(&index) {
                self.renderer.render(
                    &render_state.device,
                    &render_state.queue,
                    &existing.slot.target,
                    asset,
                    yaw,
                    0.0,
                    0.0,
                );
                existing.signature = sig;
            } else {
                let target = RenderTarget::new(&render_state.device, tw, th);
                self.renderer.render(
                    &render_state.device,
                    &render_state.queue,
                    &target,
                    asset,
                    yaw,
                    0.0,
                    0.0,
                );
                let tex_id = render_state.renderer.write().register_native_texture(
                    &render_state.device,
                    &target.resolve_view,
                    wgpu::FilterMode::Linear,
                );
                self.thumbs.insert(
                    index,
                    CachedThumb {
                        slot: SlotRender { target, tex_id },
                        signature: sig,
                    },
                );
            }
        }

        self.thumbs.get(&index).unwrap().slot.tex_id
    }

    pub fn cached_mesh(&self, index: usize) -> Option<&CassetteMesh> {
        self.assets.get(&index).map(|a| &a.mesh)
    }
}

/// Scales `(width, height)` uniformly if either dimension exceeds `max_dim`,
/// preserving the exact viewport aspect ratio so maximized/HiDPI/ultrawide windows never stretch the 3D render.
fn fit_render_dimensions(width: u32, height: u32, max_dim: u32) -> (u32, u32) {
    let wf = width.max(64) as f32;
    let hf = height.max(48) as f32;
    let max_f = max_dim.max(256) as f32;
    let scale = (max_f / wf).min(max_f / hf).min(1.0);
    let w = (wf * scale).round().max(64.0) as u32;
    let h = (hf * scale).round().max(48.0) as u32;
    (w, h)
}

fn ensure_slot(
    slot: &mut Option<SlotRender>,
    render_state: &egui_wgpu::RenderState,
    w: u32,
    h: u32,
) {
    let recreate = match slot {
        Some(s) => s.target.width != w || s.target.height != h,
        None => true,
    };
    if recreate {
        let target = RenderTarget::new(&render_state.device, w, h);
        let mut r = render_state.renderer.write();
        if let Some(old) = slot.as_mut() {
            r.update_egui_texture_from_wgpu_texture(
                &render_state.device,
                &target.resolve_view,
                wgpu::FilterMode::Linear,
                old.tex_id,
            );
            old.target = target;
        } else {
            let tex_id = r.register_native_texture(
                &render_state.device,
                &target.resolve_view,
                wgpu::FilterMode::Linear,
            );
            *slot = Some(SlotRender { target, tex_id });
        }
    }
}

fn cassette_visual_signature(c: &Cassette) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    c.design.design.hash(&mut h);
    c.design.case_color.hash(&mut h);
    ((c.design.effective_translucency() * 100.0).round() as u32).hash(&mut h);
    c.design.label_colors.hash(&mut h);
    c.design.spool_color.hash(&mut h);
    c.design.text_color.hash(&mut h);
    c.design.header_font_family.hash(&mut h);
    c.design.body_text_font_family.hash(&mut h);
    c.side_a.header_line.hash(&mut h);
    c.side_a.body_text.hash(&mut h);
    c.side_b.header_line.hash(&mut h);
    c.side_b.body_text.hash(&mut h);
    c.tape_length_minutes().hash(&mut h);
    h.finish()
}
