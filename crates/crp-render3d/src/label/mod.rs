use cosmic_text::{
    Attrs, Buffer, Color as CtColor, Family, FontSystem, Metrics, Shaping, SwashCache, Weight, Wrap,
};
use crp_core::model::{CassetteDesign, CassetteDesignModel, CassetteSide, LabelShape, RgbColor};
use std::collections::BTreeSet;
use tiny_skia::{
    Color, FillRule, GradientStop, LinearGradient, Paint, Path, PathBuilder, Pixmap, Point, Rect,
    SpreadMode, Stroke, Transform,
};

/// Oversampling factor for baked cassette sticker textures (`3x` -> `2040×960` for Full labels),
/// paired with GPU mipmaps + 16x anisotropic filtering for razor-sharp typography at any zoom or angle.
const LABEL_SCALE: u32 = 3;

#[inline]
fn label_xform() -> Transform {
    Transform::from_scale(LABEL_SCALE as f32, LABEL_SCALE as f32)
}

#[derive(Debug, Clone)]
pub struct RgbaBitmap {
    pub width: u32,
    pub height: u32,
    /// Straight (unpremultiplied) RGBA8 bytes suitable for `wgpu::TextureFormat::Rgba8UnormSrgb`.
    pub rgba: Vec<u8>,
}

/// Shared system font cache & text rasterizer for baking cassette sticker labels into GPU textures.
pub struct LabelBaker {
    font_system: FontSystem,
    swash_cache: SwashCache,
    available_families: Vec<String>,
}

impl Default for LabelBaker {
    fn default() -> Self {
        Self::new()
    }
}

impl LabelBaker {
    pub fn new() -> Self {
        let font_system = FontSystem::new();
        let mut set = BTreeSet::new();
        for face in font_system.db().faces() {
            if let Some((name, _)) = face.families.first() {
                set.insert(name.clone());
            }
        }
        let mut available_families: Vec<String> = set.into_iter().collect();
        if available_families.is_empty() {
            available_families.push("Arial".to_string());
        }
        Self {
            font_system,
            swash_cache: SwashCache::new(),
            available_families,
        }
    }

    pub fn font_families(&self) -> &[String] {
        &self.available_families
    }

    /// Bakes one side's label texture at crisp resolution for the given `CassetteDesignModel`.
    pub fn bake_label(
        &mut self,
        design: &CassetteDesignModel,
        side: &CassetteSide,
        tape_minutes: u32,
    ) -> RgbaBitmap {
        let shape = design.design.label_shape();
        let (w, h) = match shape {
            LabelShape::Full => (680u32, 320u32),
            LabelShape::MinimalOval => (680u32, 110u32),
            LabelShape::CenterBand => (680u32, 270u32),
            LabelShape::TopStrip => (680u32, 108u32),
        };

        let mut pixmap = Pixmap::new(w * LABEL_SCALE, h * LABEL_SCALE).expect("label pixmap");
        let wf = w as f32;
        let hf = h as f32;
        let primary = design.label_color(0);
        let secondary = design.label_color(1);
        let text_col = design.text_color;
        let side_letter = side.side.as_str();
        let mins_str = format!("C-{tape_minutes}");
        let mins_num = format!("{tape_minutes}");
        let dur_secs = side.audio_duration_seconds().round() as u64;
        let dur_str = format!("{:02}:{:02}", dur_secs / 60, dur_secs % 60);
        let quality = if side.quality_bitrate.is_empty() {
            "STEREO".to_string()
        } else {
            format!("{} {}", side.quality_bitrate, side.quality_channels)
        };

        match design.design {
            CassetteDesign::Basic => {
                fill_rect(&mut pixmap, 0.0, 0.0, wf, hf, primary);
                fill_round_rect(&mut pixmap, 6.0, 6.0, wf - 12.0, hf - 12.0, 12.0, primary.darker().darker());
                fill_rect(&mut pixmap, 0.0, 22.0, wf, 82.0, primary);
                draw_writing_lines(&mut pixmap, 26.0, wf - 26.0, &[52.0, 82.0], primary.darker());
                self.draw_text_centered(&mut pixmap, wf * 0.92, hf * 0.62, side_letter, 36.0, true, &design.header_font_family, text_col);
                self.draw_text_centered(&mut pixmap, wf * 0.14, hf * 0.56, &quality, 14.0, true, &design.body_text_font_family, text_col);
                self.draw_text_centered(&mut pixmap, wf * 0.50, hf * 0.89, &format!("{mins_str}  •  {dur_str}"), 18.0, true, &design.body_text_font_family, text_col);
                self.draw_header_body(&mut pixmap, wf, 24.0, 62.0, side, design, text_col);
            }
            CassetteDesign::Rainbow => {
                fill_rect(&mut pixmap, 0.0, 0.0, wf, hf, primary);
                fill_round_rect(&mut pixmap, 6.0, 6.0, wf - 12.0, hf - 12.0, 12.0, secondary);
                let stripes = [
                    RgbColor::new(234, 83, 112),
                    RgbColor::new(238, 122, 81),
                    RgbColor::new(239, 234, 110),
                    RgbColor::new(37, 128, 67),
                    RgbColor::new(32, 139, 202),
                ];
                let band_h = 128.0 / stripes.len() as f32;
                for (i, c) in stripes.iter().enumerate() {
                    fill_rect(&mut pixmap, 6.0, 120.0 + i as f32 * band_h, wf - 12.0, band_h + 0.5, *c);
                }
                fill_rect(&mut pixmap, 0.0, 20.0, wf, 84.0, primary);
                draw_writing_lines(&mut pixmap, 26.0, wf - 26.0, &[50.0, 80.0], primary.darker());
                self.draw_text_centered(&mut pixmap, wf * 0.92, hf * 0.62, side_letter, 34.0, true, &design.header_font_family, secondary.contrast_text());
                self.draw_text_centered(&mut pixmap, wf * 0.50, hf * 0.89, &format!("{mins_str}  •  {dur_str}"), 18.0, true, &design.body_text_font_family, secondary.contrast_text());
                self.draw_header_body(&mut pixmap, wf, 24.0, 60.0, side, design, text_col);
            }
            CassetteDesign::Plain => {
                fill_rect(&mut pixmap, 0.0, 0.0, wf, hf, primary);
                fill_round_rect(&mut pixmap, 6.0, 6.0, wf - 12.0, hf - 12.0, 12.0, secondary);
                fill_rect(&mut pixmap, 0.0, 120.0, wf, 128.0, primary);
                draw_writing_lines(&mut pixmap, 26.0, wf - 26.0, &[46.0, 78.0], secondary.darker());
                self.draw_text_centered(&mut pixmap, wf * 0.92, hf * 0.62, side_letter, 34.0, true, &design.header_font_family, primary.contrast_text());
                self.draw_text_centered(&mut pixmap, wf * 0.50, hf * 0.89, &format!("{mins_str}  •  {dur_str}"), 18.0, true, &design.body_text_font_family, text_col);
                self.draw_header_body(&mut pixmap, wf, 22.0, 58.0, side, design, text_col);
            }
            CassetteDesign::Chrome90 => {
                let dark = RgbColor::from_hex(0x1F2228);
                let band = if primary.luminance() > 0.78 { secondary } else { primary };
                let ink = band.contrast_text();
                fill_rect(&mut pixmap, 0.0, 0.0, wf, hf, dark);
                fill_vgrad_round_rect(&mut pixmap, 14.0, 10.0, wf - 28.0, 78.0, 12.0, band.lighten(0.10), band.scale(0.84));
                draw_writing_lines(&mut pixmap, 28.0, wf - 28.0, &[46.0, 72.0], band.mix(ink, 0.25));
                fill_round_rect(&mut pixmap, 24.0, 272.0, 38.0, 34.0, 6.0, band);
                self.draw_text_centered(&mut pixmap, 43.0, 289.0, side_letter, 22.0, true, &design.header_font_family, ink);
                self.draw_text_centered(&mut pixmap, wf - 58.0, 289.0, &mins_str, 20.0, true, &design.header_font_family, band.lighten(0.25));
                self.draw_text_centered(&mut pixmap, wf * 0.50, 289.0, &format!("HIGH BIAS CrO2  •  {dur_str}"), 16.0, true, &design.body_text_font_family, RgbColor::from_hex(0xD8DDE4));
                self.draw_header_body(&mut pixmap, wf, 18.0, 52.0, side, design, ink);
            }
            CassetteDesign::GoldStudio => {
                let gold = RgbColor::from_hex(0xD4AF37).mix(primary, 0.45);
                fill_vgrad_round_rect(&mut pixmap, 0.0, 0.0, wf, hf, 0.0, gold.scale(0.82), gold.scale(0.52));
                fill_round_rect(&mut pixmap, 10.0, 10.0, wf - 20.0, hf - 20.0, 8.0, RgbColor::from_hex(0x181611));
                fill_rect(&mut pixmap, 22.0, hf - 22.0, wf - 44.0, 3.0, gold);
                self.draw_text_centered(&mut pixmap, 48.0, hf * 0.50, side_letter, 32.0, true, &design.header_font_family, gold);
                self.draw_text_centered(&mut pixmap, wf - 56.0, hf * 0.50, &mins_str, 20.0, true, &design.header_font_family, gold);
                self.draw_text_centered(&mut pixmap, wf * 0.50, hf * 0.40, &side.header_line, 24.0, true, &design.header_font_family, RgbColor::from_hex(0xF6ECC9));
                self.draw_text_centered(&mut pixmap, wf * 0.50, hf * 0.72, &format!("STUDIO MASTER  •  {dur_str}"), 13.0, false, &design.body_text_font_family, gold);
            }
            CassetteDesign::Diagonal90 => {
                fill_rect(&mut pixmap, 0.0, 0.0, wf, hf, secondary);
                // Bold diagonal retro stripe across bottom-left to top-right
                draw_diagonal_band(&mut pixmap, 0.0, hf, wf * 0.65, 0.0, 95.0, primary);
                draw_diagonal_band(&mut pixmap, wf * 0.12, hf, wf * 0.80, 0.0, 26.0, primary.lighten(0.28));
                fill_round_rect(&mut pixmap, 18.0, 14.0, wf - 36.0, 82.0, 10.0, RgbColor::from_hex(0xF7F4EC));
                draw_writing_lines(&mut pixmap, 30.0, wf - 30.0, &[48.0, 76.0], RgbColor::from_hex(0xC8C2B4));
                self.draw_text_centered(&mut pixmap, 52.0, 286.0, side_letter, 30.0, true, &design.header_font_family, primary.contrast_text());
                self.draw_text_centered(&mut pixmap, wf - 62.0, 286.0, &mins_str, 22.0, true, &design.header_font_family, secondary.contrast_text());
                self.draw_header_body(&mut pixmap, wf, 20.0, 56.0, side, design, RgbColor::from_hex(0x181A1E));
            }
            CassetteDesign::TechGrid => {
                let bg = RgbColor::from_hex(0x14181F);
                fill_rect(&mut pixmap, 0.0, 0.0, wf, hf, bg);
                // Technical subtle grid lines
                let grid_col = primary.mix(bg, 0.68);
                for gx in (20..w).step_by(24) {
                    fill_rect(&mut pixmap, gx as f32, 8.0, 1.0, hf - 16.0, grid_col);
                }
                for gy in (16..h).step_by(24) {
                    fill_rect(&mut pixmap, 8.0, gy as f32, wf - 16.0, 1.0, grid_col);
                }
                fill_rect(&mut pixmap, 16.0, 12.0, wf - 32.0, 62.0, primary.scale(0.85));
                self.draw_text_centered(&mut pixmap, 48.0, 42.0, side_letter, 28.0, true, &design.header_font_family, primary.contrast_text());
                self.draw_text_centered(&mut pixmap, wf - 54.0, 42.0, &mins_num, 24.0, true, &design.header_font_family, primary.contrast_text());
                self.draw_text_centered(&mut pixmap, wf * 0.50, 42.0, &side.header_line, 23.0, true, &design.header_font_family, primary.contrast_text());
                self.draw_text_centered(&mut pixmap, wf * 0.50, hf - 22.0, &format!("DIGITAL READY  •  {dur_str}"), 15.0, true, &design.body_text_font_family, primary.lighten(0.35));
            }
            CassetteDesign::Neon90 => {
                let bg = RgbColor::from_hex(0x141224);
                fill_rect(&mut pixmap, 0.0, 0.0, wf, hf, bg);
                fill_rect(&mut pixmap, 14.0, 96.0, wf - 28.0, 6.0, primary);
                fill_rect(&mut pixmap, 14.0, 106.0, wf - 28.0, 4.0, secondary);
                fill_rect(&mut pixmap, 14.0, hf - 48.0, wf - 28.0, 4.0, secondary);
                self.draw_text_centered(&mut pixmap, 52.0, 286.0, side_letter, 30.0, true, &design.header_font_family, primary);
                self.draw_text_centered(&mut pixmap, wf - 58.0, 286.0, &mins_str, 22.0, true, &design.header_font_family, secondary);
                self.draw_text_centered(&mut pixmap, wf * 0.50, 286.0, &dur_str, 18.0, true, &design.body_text_font_family, RgbColor::WHITE);
                self.draw_header_body(&mut pixmap, wf, 20.0, 56.0, side, design, RgbColor::from_hex(0xF6F6FF));
            }
            CassetteDesign::MetalPro => {
                fill_vgrad_round_rect(&mut pixmap, 0.0, 0.0, wf, hf, 0.0, RgbColor::from_hex(0x2F343C), RgbColor::from_hex(0x1A1D22));
                fill_rect(&mut pixmap, 12.0, 12.0, wf - 24.0, 58.0, primary);
                let ink = primary.contrast_text();
                self.draw_text_centered(&mut pixmap, 48.0, 41.0, side_letter, 28.0, true, &design.header_font_family, ink);
                self.draw_text_centered(&mut pixmap, wf - 58.0, 41.0, &mins_str, 20.0, true, &design.header_font_family, ink);
                self.draw_text_centered(&mut pixmap, wf * 0.50, 41.0, &side.header_line, 22.0, true, &design.header_font_family, ink);
                self.draw_text_centered(&mut pixmap, wf * 0.50, hf - 22.0, &format!("TYPE IV METAL  •  {dur_str}"), 15.0, true, &design.body_text_font_family, RgbColor::from_hex(0xDCE2EC));
            }
            CassetteDesign::Sunburst90 => {
                fill_vgrad_round_rect(&mut pixmap, 0.0, 0.0, wf, hf, 0.0, primary, secondary);
                fill_round_rect(&mut pixmap, 20.0, 14.0, wf - 40.0, 84.0, 12.0, RgbColor::from_hex(0xFBF6E8));
                draw_writing_lines(&mut pixmap, 36.0, wf - 36.0, &[46.0, 74.0], primary.mix(secondary, 0.4));
                self.draw_text_centered(&mut pixmap, 54.0, 286.0, &mins_num, 30.0, true, &design.header_font_family, RgbColor::WHITE);
                self.draw_text_centered(&mut pixmap, wf - 54.0, 286.0, side_letter, 30.0, true, &design.header_font_family, RgbColor::WHITE);
                self.draw_text_centered(&mut pixmap, wf * 0.50, 294.0, &dur_str, 18.0, true, &design.body_text_font_family, RgbColor::WHITE);
                self.draw_header_body(&mut pixmap, wf, 20.0, 56.0, side, design, RgbColor::from_hex(0x231A14));
            }
            CassetteDesign::CrystalClear => {
                fill_vgrad_round_rect(&mut pixmap, 0.0, 0.0, wf, hf, 0.0, secondary.lighten(0.08), secondary.scale(0.88));
                fill_round_rect(&mut pixmap, 14.0, 18.0, 44.0, hf - 36.0, 8.0, primary);
                self.draw_text_centered(&mut pixmap, 36.0, hf * 0.50, side_letter, 30.0, true, &design.header_font_family, primary.contrast_text());
                self.draw_text_centered(&mut pixmap, wf - 46.0, hf * 0.50, &mins_num, 24.0, true, &design.header_font_family, primary);
                self.draw_text_centered(&mut pixmap, wf * 0.50, hf * 0.48, &side.header_line, 26.0, true, &design.header_font_family, text_col);
            }
            CassetteDesign::Panorama80 => {
                fill_vgrad_round_rect(&mut pixmap, 0.0, 0.0, wf, hf, 0.0, RgbColor::from_hex(0x1E232B), RgbColor::from_hex(0x12151B));
                fill_rect(&mut pixmap, 14.0, hf - 14.0, wf - 28.0, 4.0, primary);
                fill_round_rect(&mut pixmap, 18.0, 18.0, 44.0, 54.0, 8.0, primary);
                self.draw_text_centered(&mut pixmap, 40.0, 45.0, side_letter, 26.0, true, &design.header_font_family, primary.contrast_text());
                self.draw_text_centered(&mut pixmap, wf - 54.0, 45.0, &mins_str, 18.0, true, &design.header_font_family, primary.lighten(0.30));
                self.draw_text_centered(&mut pixmap, wf * 0.50, 45.0, &side.header_line, 24.0, true, &design.header_font_family, RgbColor::WHITE);
            }
            // ── 10 Additional Vintage / Studio / Art Editions ────────────────────────
            CassetteDesign::MaxellGold => {
                // Iconic black matte XLII-S WideWindow sticker with twin gold pinstripes
                let matte = RgbColor::from_hex(0x16181C);
                let accent = if primary.luminance() < 0.25 { RgbColor::from_hex(0xDFB13B) } else { primary };
                let cream = RgbColor::from_hex(0xF6F0E0);
                fill_rect(&mut pixmap, 0.0, 0.0, wf, hf, matte);
                // Top writing card
                fill_round_rect(&mut pixmap, 18.0, 10.0, wf - 36.0, 74.0, 8.0, cream);
                draw_writing_lines(&mut pixmap, 32.0, wf - 32.0, &[42.0, 68.0], accent.mix(cream, 0.45));
                // Twin metallic pinstripes framing the wide window
                fill_rect(&mut pixmap, 12.0, 88.0, wf - 24.0, 3.0, accent);
                fill_rect(&mut pixmap, 12.0, 264.0, wf - 24.0, 3.0, accent);
                fill_rect(&mut pixmap, 12.0, 270.0, wf - 24.0, 1.5, accent.scale(0.65));
                // Diamond side badge on bottom left
                fill_diamond(&mut pixmap, 44.0, 294.0, 19.0, 17.0, accent);
                self.draw_text_centered(&mut pixmap, 44.0, 294.0, side_letter, 18.0, true, &design.header_font_family, accent.contrast_text());
                self.draw_text_centered(&mut pixmap, wf - 54.0, 294.0, &mins_str, 21.0, true, &design.header_font_family, accent);
                self.draw_text_centered(&mut pixmap, wf * 0.50, 294.0, &format!("XLII-S  •  EPITAXIAL  •  {dur_str}"), 14.5, true, &design.body_text_font_family, RgbColor::from_hex(0xE8DFC5));
                self.draw_header_body(&mut pixmap, wf, 14.0, 48.0, side, design, RgbColor::from_hex(0x16181C));
            }
            CassetteDesign::TdkClassic => {
                // Classic TDK D / SA geometric sticker with bold lower block & angled notch
                let paper = RgbColor::from_hex(0xF7F7F5);
                let ink = primary.contrast_text();
                fill_rect(&mut pixmap, 0.0, 0.0, wf, hf, paper);
                // Top thin color accent cap
                fill_rect(&mut pixmap, 0.0, 0.0, wf, 12.0, primary);
                // Side wings & bottom band in bold primary with secondary bevel stripe
                fill_rect(&mut pixmap, 0.0, 126.0, wf, hf - 126.0, primary);
                fill_rect(&mut pixmap, 0.0, 118.0, wf, 8.0, secondary);
                // Angled dynamic accent wedges on left/right wings
                fill_polygon(&mut pixmap, &[(0.0, 238.0), (112.0, 238.0), (88.0, 320.0), (0.0, 320.0)], primary.scale(0.76));
                fill_polygon(&mut pixmap, &[(wf, 238.0), (wf - 112.0, 238.0), (wf - 88.0, 320.0), (wf, 320.0)], primary.scale(0.76));
                draw_writing_lines(&mut pixmap, 26.0, wf - 26.0, &[50.0, 82.0, 106.0], RgbColor::from_hex(0xC2C6CE));
                // Iconic side letter square on left wing
                fill_round_rect(&mut pixmap, 26.0, 152.0, 56.0, 56.0, 6.0, paper);
                self.draw_text_centered(&mut pixmap, 54.0, 180.0, side_letter, 34.0, true, &design.header_font_family, primary);
                // Large duration number on right wing
                self.draw_text_centered(&mut pixmap, wf - 54.0, 180.0, &mins_num, 32.0, true, &design.header_font_family, ink);
                self.draw_text_centered(&mut pixmap, wf * 0.50, 282.0, &format!("DYNAMIC PRECISION  •  {mins_str}  •  {dur_str}"), 16.0, true, &design.body_text_font_family, ink);
                self.draw_header_body(&mut pixmap, wf, 22.0, 58.0, side, design, RgbColor::from_hex(0x181B20));
            }
            CassetteDesign::SonyTriband => {
                // Retro Sony HF-S cascading three-tone ribbon across middle & bottom
                let paper = RgbColor::from_hex(0xFAF9F6);
                let mid = primary.mix(secondary, 0.5);
                fill_rect(&mut pixmap, 0.0, 0.0, wf, hf, paper);
                // Three crisp cascading bands
                fill_rect(&mut pixmap, 0.0, 120.0, wf, 44.0, primary);
                fill_rect(&mut pixmap, 0.0, 164.0, wf, 44.0, mid);
                fill_rect(&mut pixmap, 0.0, 208.0, wf, 44.0, secondary);
                fill_rect(&mut pixmap, 0.0, 252.0, wf, hf - 252.0, RgbColor::from_hex(0x1C1E24));
                draw_writing_lines(&mut pixmap, 28.0, wf - 28.0, &[48.0, 80.0, 108.0], RgbColor::from_hex(0xC8CDD6));
                // Left/right side pill badges on dark footer
                fill_round_rect(&mut pixmap, 24.0, 268.0, 52.0, 36.0, 18.0, primary);
                self.draw_text_centered(&mut pixmap, 50.0, 286.0, side_letter, 22.0, true, &design.header_font_family, primary.contrast_text());
                self.draw_text_centered(&mut pixmap, wf - 56.0, 286.0, &mins_str, 20.0, true, &design.header_font_family, secondary.lighten(0.25));
                self.draw_text_centered(&mut pixmap, wf * 0.50, 286.0, &format!("SUPER FIDELITY HF-S  •  {dur_str}"), 15.0, true, &design.body_text_font_family, RgbColor::from_hex(0xEDF0F5));
                self.draw_header_body(&mut pixmap, wf, 20.0, 56.0, side, design, RgbColor::from_hex(0x16181C));
            }
            CassetteDesign::BasfRetro70 => {
                // Late-70s German Swiss-grid minimalist sticker (BASF LH Extra)
                let warm_paper = RgbColor::from_hex(0xF3ECE0);
                let dark = RgbColor::from_hex(0x1E1B18);
                fill_rect(&mut pixmap, 0.0, 0.0, wf, hf, warm_paper);
                // Thick architectural top bar
                fill_rect(&mut pixmap, 0.0, 0.0, wf, 20.0, primary);
                // Left & right Swiss index columns
                fill_rect(&mut pixmap, 14.0, 132.0, 96.0, 106.0, dark);
                fill_rect(&mut pixmap, wf - 110.0, 132.0, 96.0, 106.0, primary);
                // Crisp alternating micro-stripes along the bottom
                for i in 0..4 {
                    let sy = 252.0 + i as f32 * 8.0;
                    fill_rect(&mut pixmap, 14.0, sy, wf - 28.0, 3.5, if i % 2 == 0 { primary } else { secondary });
                }
                draw_writing_lines(&mut pixmap, 26.0, wf - 26.0, &[58.0, 88.0, 114.0], dark.mix(warm_paper, 0.65));
                self.draw_text_centered(&mut pixmap, 62.0, 185.0, side_letter, 42.0, true, &design.header_font_family, warm_paper);
                self.draw_text_centered(&mut pixmap, wf - 62.0, 174.0, &mins_num, 32.0, true, &design.header_font_family, primary.contrast_text());
                self.draw_text_centered(&mut pixmap, wf - 62.0, 212.0, "MIN", 13.0, true, &design.body_text_font_family, primary.contrast_text());
                self.draw_text_centered(&mut pixmap, wf * 0.50, 298.0, &format!("LH EXTRA I  •  FERRO SUPER  •  {dur_str}"), 15.0, true, &design.body_text_font_family, dark);
                self.draw_header_body(&mut pixmap, wf, 28.0, 66.0, side, design, dark);
            }
            CassetteDesign::FujiWave => {
                // Late-80s Japanese Fuji DR-II smooth horizontal gradient frame (WideWindow)
                fill_hgrad_round_rect(&mut pixmap, 0.0, 0.0, wf, hf, 0.0, primary, secondary);
                // Clean white rounded writing card on top
                fill_round_rect(&mut pixmap, 18.0, 10.0, wf - 36.0, 74.0, 12.0, RgbColor::from_hex(0xFAFBF8));
                fill_rect(&mut pixmap, 32.0, 76.0, wf - 64.0, 3.0, primary);
                draw_writing_lines(&mut pixmap, 32.0, wf - 32.0, &[42.0, 66.0], RgbColor::from_hex(0xCBD3D8));
                // Floating circular side badge on bottom left
                fill_circle(&mut pixmap, 46.0, 292.0, 19.0, RgbColor::WHITE);
                self.draw_text_centered(&mut pixmap, 46.0, 292.0, side_letter, 20.0, true, &design.header_font_family, primary);
                self.draw_text_centered(&mut pixmap, wf - 54.0, 292.0, &mins_str, 20.0, true, &design.header_font_family, secondary.contrast_text());
                let mid_ink = primary.mix(secondary, 0.5).contrast_text();
                self.draw_text_centered(&mut pixmap, wf * 0.50, 292.0, &format!("DR-II HIGH BIAS  •  {dur_str}"), 15.5, true, &design.body_text_font_family, mid_ink);
                self.draw_header_body(&mut pixmap, wf, 14.0, 48.0, side, design, RgbColor::from_hex(0x162026));
            }
            CassetteDesign::BauhausGeo => {
                // Mid-century Bauhaus geometric art tape on warm parchment
                let parchment = RgbColor::from_hex(0xF5EFE2);
                let charcoal = RgbColor::from_hex(0x1B1D20);
                fill_rect(&mut pixmap, 0.0, 0.0, wf, hf, parchment);
                // Geometric compositions on left & right wings and bottom band
                fill_circle(&mut pixmap, 58.0, 186.0, 44.0, primary);
                fill_rect(&mut pixmap, 12.0, 248.0, 160.0, 56.0, charcoal);
                fill_rect(&mut pixmap, 178.0, 248.0, 240.0, 56.0, secondary);
                fill_rect(&mut pixmap, 424.0, 248.0, wf - 436.0, 56.0, primary);
                fill_polygon(&mut pixmap, &[(wf - 98.0, 142.0), (wf - 18.0, 142.0), (wf - 18.0, 228.0)], secondary);
                fill_rect(&mut pixmap, 16.0, 114.0, wf - 32.0, 4.0, charcoal);
                draw_writing_lines(&mut pixmap, 26.0, wf - 26.0, &[50.0, 82.0], charcoal.mix(parchment, 0.65));
                self.draw_text_centered(&mut pixmap, 58.0, 186.0, side_letter, 36.0, true, &design.header_font_family, primary.contrast_text());
                self.draw_text_centered(&mut pixmap, 92.0, 276.0, "BAUHAUS", 17.0, true, &design.header_font_family, parchment);
                self.draw_text_centered(&mut pixmap, 298.0, 276.0, &format!("{quality}  •  {dur_str}"), 14.5, true, &design.body_text_font_family, secondary.contrast_text());
                self.draw_text_centered(&mut pixmap, wf - 128.0, 276.0, &mins_str, 20.0, true, &design.header_font_family, primary.contrast_text());
                self.draw_header_body(&mut pixmap, wf, 18.0, 56.0, side, design, charcoal);
            }
            CassetteDesign::Vaporwave84 => {
                // Retro-futuristic 1984 Outrun CenterBand on SmokedClear shell (680x270)
                let top_col = RgbColor::from_hex(0x160C2E);
                let bot_col = primary.scale(0.55);
                fill_vgrad_round_rect(&mut pixmap, 0.0, 0.0, wf, hf, 0.0, top_col, bot_col);
                // Glowing neon horizon bars framing top and bottom
                fill_rect(&mut pixmap, 14.0, 78.0, wf - 28.0, 4.0, primary);
                fill_rect(&mut pixmap, 14.0, 85.0, wf - 28.0, 2.0, secondary);
                fill_rect(&mut pixmap, 14.0, hf - 42.0, wf - 28.0, 3.0, secondary);
                // Side vertical scanlines in left/right pillars
                for i in 0..5 {
                    let sy = 112.0 + i as f32 * 22.0;
                    fill_rect(&mut pixmap, 16.0, sy, 60.0, 4.0, primary.lighten(0.15));
                    fill_rect(&mut pixmap, wf - 76.0, sy, 60.0, 4.0, secondary.lighten(0.10));
                }
                self.draw_text_centered(&mut pixmap, 48.0, 42.0, side_letter, 30.0, true, &design.header_font_family, secondary);
                self.draw_text_centered(&mut pixmap, wf - 54.0, 42.0, &mins_num, 26.0, true, &design.header_font_family, primary.lighten(0.25));
                self.draw_text_centered(&mut pixmap, wf * 0.50, 36.0, &side.header_line, 23.0, true, &design.header_font_family, RgbColor::from_hex(0xFFF6FF));
                self.draw_text_centered(&mut pixmap, wf * 0.50, 62.0, &side.body_text, 12.5, false, &design.body_text_font_family, secondary.lighten(0.30));
                self.draw_text_centered(&mut pixmap, wf * 0.50, hf - 20.0, &format!("OUTRUN 1984  •  STEREO  •  {dur_str}"), 14.5, true, &design.body_text_font_family, RgbColor::WHITE);
            }
            CassetteDesign::BlueprintLab => {
                // Engineering drafting blueprint CenterBand on CrystalClear shell (680x270)
                let bp_bg = RgbColor::from_hex(0x0E3B6E).mix(primary, 0.35);
                let line_col = RgbColor::from_hex(0xD8EEFF);
                fill_rect(&mut pixmap, 0.0, 0.0, wf, hf, bp_bg);
                // Drafting grid
                let grid = bp_bg.lighten(0.18);
                for gx in (20..w).step_by(20) {
                    fill_rect(&mut pixmap, gx as f32, 8.0, 1.0, hf - 16.0, grid);
                }
                for gy in (16..h).step_by(20) {
                    fill_rect(&mut pixmap, 8.0, gy as f32, wf - 16.0, 1.0, grid);
                }
                // Technical double border & corner crosshairs
                stroke_rect(&mut pixmap, 10.0, 10.0, wf - 20.0, hf - 20.0, 1.8, line_col);
                for &(cx, cy) in &[(28.0, 28.0), (wf - 28.0, 28.0), (28.0, hf - 28.0), (wf - 28.0, hf - 28.0)] {
                    fill_rect(&mut pixmap, cx - 8.0, cy - 1.0, 16.0, 2.0, line_col);
                    fill_rect(&mut pixmap, cx - 1.0, cy - 8.0, 2.0, 16.0, line_col);
                }
                // Callout header box
                stroke_rect(&mut pixmap, 92.0, 16.0, wf - 184.0, 58.0, 1.5, line_col);
                self.draw_text_centered(&mut pixmap, 52.0, 45.0, side_letter, 28.0, true, &design.header_font_family, line_col);
                self.draw_text_centered(&mut pixmap, wf - 52.0, 45.0, &mins_num, 24.0, true, &design.header_font_family, line_col);
                self.draw_text_centered(&mut pixmap, wf * 0.50, 36.0, &side.header_line, 21.0, true, &design.header_font_family, RgbColor::WHITE);
                self.draw_text_centered(&mut pixmap, wf * 0.50, 58.0, &side.body_text, 12.0, false, &design.body_text_font_family, line_col);
                self.draw_text_centered(&mut pixmap, wf * 0.50, hf - 21.0, &format!("LAB SPEC 70µs  •  {mins_str}  •  {dur_str}"), 14.0, true, &design.body_text_font_family, line_col);
            }
            CassetteDesign::StudioMaster => {
                // Brushed aluminum broadcast mastering strip (MinimalOval, 680x110)
                let top_alu = RgbColor::from_hex(0xE8ECEF);
                let bot_alu = RgbColor::from_hex(0xC2CAD2);
                let ink = RgbColor::from_hex(0x1A1E24);
                fill_vgrad_round_rect(&mut pixmap, 0.0, 0.0, wf, hf, 0.0, top_alu, bot_alu);
                // Bold red/primary MASTER flag on left
                fill_round_rect(&mut pixmap, 12.0, 12.0, 74.0, hf - 24.0, 8.0, primary);
                self.draw_text_centered(&mut pixmap, 49.0, hf * 0.42, side_letter, 30.0, true, &design.header_font_family, primary.contrast_text());
                self.draw_text_centered(&mut pixmap, 49.0, hf * 0.78, "MASTER", 10.5, true, &design.body_text_font_family, primary.contrast_text());
                // Calibration micro-ticks along bottom edge
                for i in 0..=24 {
                    let tx = 104.0 + (i as f32 / 24.0) * (wf - 208.0);
                    let th = if i % 6 == 0 { 10.0 } else { 5.0 };
                    fill_rect(&mut pixmap, tx, hf - th - 6.0, 1.5, th, ink.mix(bot_alu, 0.35));
                }
                // Right technical stamp
                fill_round_rect(&mut pixmap, wf - 92.0, 14.0, 80.0, hf - 28.0, 6.0, secondary);
                self.draw_text_centered(&mut pixmap, wf - 52.0, hf * 0.40, &mins_str, 18.0, true, &design.header_font_family, secondary.contrast_text());
                self.draw_text_centered(&mut pixmap, wf - 52.0, hf * 0.72, &dur_str, 13.0, true, &design.body_text_font_family, secondary.contrast_text());
                self.draw_text_centered(&mut pixmap, wf * 0.50, hf * 0.36, &side.header_line, 23.0, true, &design.header_font_family, ink);
                self.draw_text_centered(&mut pixmap, wf * 0.50, hf * 0.66, &side.body_text, 13.0, false, &design.body_text_font_family, ink.lighten(0.20));
            }
            CassetteDesign::CyberGlass => {
                // Sleek Y2K frosted dark top-strip on CrystalClear shell (TopStrip, 680x108)
                let dark_top = RgbColor::from_hex(0x161C24);
                let dark_bot = RgbColor::from_hex(0x0D1117);
                fill_vgrad_round_rect(&mut pixmap, 0.0, 0.0, wf, hf, 0.0, dark_top, dark_bot);
                // Angled dual-accent micro-chevron bars on left & right
                fill_polygon(&mut pixmap, &[(10.0, 12.0), (30.0, 12.0), (18.0, hf - 12.0), (10.0, hf - 12.0)], primary);
                fill_polygon(&mut pixmap, &[(34.0, 12.0), (44.0, 12.0), (32.0, hf - 12.0), (22.0, hf - 12.0)], secondary);
                fill_polygon(&mut pixmap, &[(wf - 30.0, 12.0), (wf - 10.0, 12.0), (wf - 10.0, hf - 12.0), (wf - 18.0, hf - 12.0)], secondary);
                fill_polygon(&mut pixmap, &[(wf - 44.0, 12.0), (wf - 34.0, 12.0), (wf - 22.0, hf - 12.0), (wf - 32.0, hf - 12.0)], primary);
                // Sleek top/bottom glowing hairlines
                fill_rect(&mut pixmap, 52.0, 10.0, wf - 104.0, 2.5, primary);
                fill_rect(&mut pixmap, 52.0, hf - 12.5, wf - 104.0, 2.5, secondary);
                self.draw_text_centered(&mut pixmap, 74.0, hf * 0.50, side_letter, 30.0, true, &design.header_font_family, primary.lighten(0.18));
                self.draw_text_centered(&mut pixmap, wf - 78.0, hf * 0.38, &mins_str, 18.0, true, &design.header_font_family, secondary.lighten(0.18));
                self.draw_text_centered(&mut pixmap, wf - 78.0, hf * 0.70, &dur_str, 12.5, true, &design.body_text_font_family, RgbColor::from_hex(0xB8C8D8));
                self.draw_text_centered(&mut pixmap, wf * 0.50, hf * 0.38, &side.header_line, 23.0, true, &design.header_font_family, RgbColor::WHITE);
                self.draw_text_centered(&mut pixmap, wf * 0.50, hf * 0.72, &format!("TYPE IV CRYSTAL  •  {quality}"), 12.5, true, &design.body_text_font_family, primary.lighten(0.32));
            }
        }

        pixmap_to_straight_rgba(&pixmap)
    }

    fn draw_header_body(
        &mut self,
        pixmap: &mut Pixmap,
        wf: f32,
        header_y: f32,
        body_y: f32,
        side: &CassetteSide,
        design: &CassetteDesignModel,
        color: RgbColor,
    ) {
        if !side.header_line.trim().is_empty() {
            self.draw_text_centered(
                pixmap,
                wf * 0.50,
                header_y + 14.0,
                side.header_line.trim(),
                24.0,
                true,
                &design.header_font_family,
                color,
            );
        }
        if !side.body_text.trim().is_empty() {
            self.draw_text_wrapped_centered(
                pixmap,
                wf * 0.50,
                body_y + 2.0,
                side.body_text.trim(),
                13.5,
                2,
                wf - 64.0,
                &design.body_text_font_family,
                color,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_text_wrapped_centered(
        &mut self,
        pixmap: &mut Pixmap,
        cx: f32,
        top_y: f32,
        text: &str,
        font_size: f32,
        max_lines: usize,
        max_w: f32,
        family: &str,
        color: RgbColor,
    ) {
        if text.is_empty() || max_lines == 0 {
            return;
        }
        let line_h = font_size * 1.32;
        let metrics = Metrics::new(font_size, line_h);
        let mut buffer = Buffer::new(&mut self.font_system, metrics);
        buffer.set_wrap(&mut self.font_system, Wrap::WordOrGlyph);
        buffer.set_size(&mut self.font_system, Some(max_w.max(80.0)), None);

        let fam = if family.trim().is_empty() {
            Family::SansSerif
        } else {
            Family::Name(family.trim())
        };
        let attrs = Attrs::new().family(fam);
        buffer.set_text(&mut self.font_system, text, attrs, Shaping::Advanced);
        buffer.shape_until_scroll(&mut self.font_system, false);

        // Extract up to `max_lines` wrapped lines so each line can be individually centered cleanly
        let runs: Vec<String> = buffer
            .layout_runs()
            .map(|r| {
                let mut s = String::new();
                for g in r.glyphs {
                    if let Some(sub) = r.text.get(g.start..g.end) {
                        s.push_str(sub);
                    }
                }
                s.trim().to_string()
            })
            .filter(|s| !s.is_empty())
            .collect();

        let overflowed = runs.len() > max_lines;
        for (i, line) in runs.into_iter().take(max_lines).enumerate() {
            let mut rendered = line;
            if overflowed && i + 1 == max_lines {
                rendered = format!("{}...", rendered.trim_end_matches('.'));
            }
            self.draw_text_centered(
                pixmap,
                cx,
                top_y + i as f32 * line_h + font_size * 0.55,
                &rendered,
                font_size,
                false,
                family,
                color,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_text_centered(
        &mut self,
        pixmap: &mut Pixmap,
        cx: f32,
        cy: f32,
        text: &str,
        font_size: f32,
        bold: bool,
        family: &str,
        color: RgbColor,
    ) {
        if text.is_empty() {
            return;
        }
        let s = LABEL_SCALE as f32;
        let fs = font_size * s;
        let metrics = Metrics::new(fs, fs * 1.25);
        let mut buffer = Buffer::new(&mut self.font_system, metrics);
        let max_w = (pixmap.width() as f32 - 48.0 * s).max(80.0 * s);
        buffer.set_size(&mut self.font_system, Some(max_w), Some(fs * 1.6));

        let fam = if family.trim().is_empty() {
            Family::SansSerif
        } else {
            Family::Name(family.trim())
        };
        let mut attrs = Attrs::new().family(fam);
        if bold {
            attrs = attrs.weight(Weight::BOLD);
        }
        buffer.set_text(&mut self.font_system, text, attrs, Shaping::Advanced);
        buffer.shape_until_scroll(&mut self.font_system, false);

        // Compute rendered line width to center horizontally
        let line_w = buffer
            .layout_runs()
            .next()
            .map(|r| r.line_w)
            .unwrap_or(0.0);
        let start_x = (cx * s - line_w * 0.5).round() as i32;
        let start_y = (cy * s - fs * 0.62).round() as i32;

        let pw = pixmap.width() as i32;
        let ph = pixmap.height() as i32;
        let data = pixmap.data_mut();
        let ct_col = CtColor::rgb(color.r, color.g, color.b);

        buffer.draw(&mut self.font_system, &mut self.swash_cache, ct_col, |x, y, w, h, c| {
            let a = c.a();
            if a == 0 || w == 0 || h == 0 {
                return;
            }
            let px = start_x + x;
            let py = start_y + y;
            if px < 0 || py < 0 || px >= pw || py >= ph {
                return;
            }
            let idx = ((py as usize) * (pw as usize) + (px as usize)) * 4;
            let alpha = a as f32 / 255.0;
            let inv = 1.0 - alpha;
            // Premultiplied blending into tiny-skia pixmap
            let sr = (c.r() as f32) * alpha;
            let sg = (c.g() as f32) * alpha;
            let sb = (c.b() as f32) * alpha;
            let sa = a as f32;
            data[idx] = (sr + data[idx] as f32 * inv).clamp(0.0, 255.0) as u8;
            data[idx + 1] = (sg + data[idx + 1] as f32 * inv).clamp(0.0, 255.0) as u8;
            data[idx + 2] = (sb + data[idx + 2] as f32 * inv).clamp(0.0, 255.0) as u8;
            data[idx + 3] = (sa + data[idx + 3] as f32 * inv).clamp(0.0, 255.0) as u8;
        });
    }
}

/// Bakes the iconic standard-cassette window scale tick marks (`0 · 50 · 100`) onto a transparent RGBA texture.
pub fn bake_window_glass_texture() -> RgbaBitmap {
    let (w, h) = (256u32, 128u32);
    let mut pixmap = Pixmap::new(w * LABEL_SCALE, h * LABEL_SCALE).expect("window glass pixmap");
    let tick_col = RgbColor::from_hex(0xE8EEF6);

    for i in 0..=10 {
        let x = 28.0 + (i as f32 / 10.0) * (w as f32 - 56.0);
        let major = i % 5 == 0;
        let th = if major { 18.0 } else { 10.0 };
        let tw = if major { 3.0 } else { 2.0 };
        fill_rect(&mut pixmap, x - tw * 0.5, 16.0, tw, th, tick_col);
        fill_rect(&mut pixmap, x - tw * 0.5, h as f32 - 16.0 - th, tw, th, tick_col);
    }
    pixmap_to_straight_rgba(&pixmap)
}

fn skia_color(c: RgbColor, a: u8) -> Color {
    Color::from_rgba8(c.r, c.g, c.b, a)
}

fn fill_rect(pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, c: RgbColor) {
    let s = LABEL_SCALE as f32;
    let sw = (w * s).max(1.0);
    let sh = (h * s).max(1.0);
    let Some(rect) = Rect::from_xywh(x * s, y * s, sw, sh) else {
        return;
    };
    let mut paint = Paint::default();
    paint.set_color(skia_color(c, 255));
    // Avoid tiny-skia 0.11 hairline_aa debug assert on thin (< 2px) AA rects
    paint.anti_alias = sw >= 2.0 && sh >= 2.0;
    pixmap.fill_rect(rect, &paint, Transform::identity(), None);
}

fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.quad_to(x + w, y, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.quad_to(x + w, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.quad_to(x, y + h, x, y + h - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
    pb.finish()
}

fn fill_round_rect(pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, c: RgbColor) {
    if let Some(path) = rounded_rect_path(x, y, w, h, r) {
        let mut paint = Paint::default();
        paint.set_color(skia_color(c, 255));
        paint.anti_alias = true;
        pixmap.fill_path(&path, &paint, FillRule::Winding, label_xform(), None);
    }
}

fn fill_vgrad_round_rect(
    pixmap: &mut Pixmap,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    top: RgbColor,
    bot: RgbColor,
) {
    if let Some(path) = rounded_rect_path(x, y, w, h, r) {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        if let Some(shader) = LinearGradient::new(
            Point::from_xy(x, y),
            Point::from_xy(x, y + h),
            vec![
                GradientStop::new(0.0, skia_color(top, 255)),
                GradientStop::new(1.0, skia_color(bot, 255)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        ) {
            paint.shader = shader;
        } else {
            paint.set_color(skia_color(top, 255));
        }
        pixmap.fill_path(&path, &paint, FillRule::Winding, label_xform(), None);
    }
}

fn draw_writing_lines(pixmap: &mut Pixmap, x0: f32, x1: f32, ys: &[f32], color: RgbColor) {
    let mut paint = Paint::default();
    paint.set_color(skia_color(color, 130));
    paint.anti_alias = true;
    let stroke = Stroke {
        width: 1.5,
        ..Default::default()
    };
    for &y in ys {
        let mut pb = PathBuilder::new();
        pb.move_to(x0, y);
        pb.line_to(x1, y);
        if let Some(path) = pb.finish() {
            pixmap.stroke_path(&path, &paint, &stroke, label_xform(), None);
        }
    }
}

fn draw_diagonal_band(pixmap: &mut Pixmap, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, color: RgbColor) {
    let mut pb = PathBuilder::new();
    pb.move_to(x0, y0);
    pb.line_to(x1, y1);
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(skia_color(color, 255));
        paint.anti_alias = true;
        let stroke = Stroke {
            width,
            ..Default::default()
        };
        pixmap.stroke_path(&path, &paint, &stroke, label_xform(), None);
    }
}

fn fill_hgrad_round_rect(
    pixmap: &mut Pixmap,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    left: RgbColor,
    right: RgbColor,
) {
    if let Some(path) = rounded_rect_path(x, y, w, h, r) {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        if let Some(shader) = LinearGradient::new(
            Point::from_xy(x, y),
            Point::from_xy(x + w, y),
            vec![
                GradientStop::new(0.0, skia_color(left, 255)),
                GradientStop::new(1.0, skia_color(right, 255)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        ) {
            paint.shader = shader;
        } else {
            paint.set_color(skia_color(left, 255));
        }
        pixmap.fill_path(&path, &paint, FillRule::Winding, label_xform(), None);
    }
}

fn fill_circle(pixmap: &mut Pixmap, cx: f32, cy: f32, r: f32, c: RgbColor) {
    if let Some(path) = PathBuilder::from_circle(cx, cy, r) {
        let mut paint = Paint::default();
        paint.set_color(skia_color(c, 255));
        paint.anti_alias = true;
        pixmap.fill_path(&path, &paint, FillRule::Winding, label_xform(), None);
    }
}

fn fill_diamond(pixmap: &mut Pixmap, cx: f32, cy: f32, rx: f32, ry: f32, c: RgbColor) {
    fill_polygon(
        pixmap,
        &[(cx, cy - ry), (cx + rx, cy), (cx, cy + ry), (cx - rx, cy)],
        c,
    );
}

fn fill_polygon(pixmap: &mut Pixmap, pts: &[(f32, f32)], c: RgbColor) {
    if pts.len() < 3 {
        return;
    }
    let mut pb = PathBuilder::new();
    pb.move_to(pts[0].0, pts[0].1);
    for &(x, y) in &pts[1..] {
        pb.line_to(x, y);
    }
    pb.close();
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(skia_color(c, 255));
        paint.anti_alias = true;
        pixmap.fill_path(&path, &paint, FillRule::Winding, label_xform(), None);
    }
}

fn stroke_rect(pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, width: f32, c: RgbColor) {
    let t = width.max(1.0);
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    fill_rect(pixmap, x, y, w, t, c);
    fill_rect(pixmap, x, y + h - t, w, t, c);
    fill_rect(pixmap, x, y, t, h, c);
    fill_rect(pixmap, x + w - t, y, t, h, c);
}

fn pixmap_to_straight_rgba(pixmap: &Pixmap) -> RgbaBitmap {
    let src = pixmap.data();
    let mut rgba = vec![0u8; src.len()];
    for (dst_px, src_px) in rgba.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
        let a = src_px[3];
        if a == 0 {
            dst_px.copy_from_slice(&[0, 0, 0, 0]);
        } else if a == 255 {
            dst_px.copy_from_slice(src_px);
        } else {
            let af = a as f32 / 255.0;
            dst_px[0] = ((src_px[0] as f32 / af).min(255.0)) as u8;
            dst_px[1] = ((src_px[1] as f32 / af).min(255.0)) as u8;
            dst_px[2] = ((src_px[2] as f32 / af).min(255.0)) as u8;
            dst_px[3] = a;
        }
    }
    RgbaBitmap {
        width: pixmap.width(),
        height: pixmap.height(),
        rgba,
    }
}
