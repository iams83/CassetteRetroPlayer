use serde::{Deserialize, Serialize};
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// RGB color stored in `#RRGGBB` uppercase hex format for 100% compatibility with Java's `~/.cassettelibrary.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl RgbColor {
    pub const WHITE: Self = Self::new(255, 255, 255);
    pub const BLACK: Self = Self::new(0, 0, 0);

    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub const fn from_hex(hex: u32) -> Self {
        Self {
            r: ((hex >> 16) & 0xFF) as u8,
            g: ((hex >> 8) & 0xFF) as u8,
            b: (hex & 0xFF) as u8,
        }
    }

    pub fn to_hex_string(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn parse_hex(s: &str) -> Option<Self> {
        let s = s.trim().strip_prefix('#').unwrap_or(s.trim());
        if s.len() != 6 {
            return None;
        }
        let r = u8::from_str_radix(&s[0..2], 16).ok()?;
        let g = u8::from_str_radix(&s[2..4], 16).ok()?;
        let b = u8::from_str_radix(&s[4..6], 16).ok()?;
        Some(Self { r, g, b })
    }

    pub fn to_f32_rgb(self) -> [f32; 3] {
        [
            self.r as f32 / 255.0,
            self.g as f32 / 255.0,
            self.b as f32 / 255.0,
        ]
    }

    pub fn to_f32_rgba(self, alpha: f32) -> [f32; 4] {
        [
            self.r as f32 / 255.0,
            self.g as f32 / 255.0,
            self.b as f32 / 255.0,
            alpha,
        ]
    }

    pub fn darker(self) -> Self {
        Self {
            r: (self.r as f32 * 0.7).round() as u8,
            g: (self.g as f32 * 0.7).round() as u8,
            b: (self.b as f32 * 0.7).round() as u8,
        }
    }

    pub fn scale(self, factor: f32) -> Self {
        Self {
            r: (self.r as f32 * factor).clamp(0.0, 255.0).round() as u8,
            g: (self.g as f32 * factor).clamp(0.0, 255.0).round() as u8,
            b: (self.b as f32 * factor).clamp(0.0, 255.0).round() as u8,
        }
    }

    pub fn lighten(self, amount: f32) -> Self {
        Self {
            r: (self.r as f32 + (255.0 - self.r as f32) * amount)
                .clamp(0.0, 255.0)
                .round() as u8,
            g: (self.g as f32 + (255.0 - self.g as f32) * amount)
                .clamp(0.0, 255.0)
                .round() as u8,
            b: (self.b as f32 + (255.0 - self.b as f32) * amount)
                .clamp(0.0, 255.0)
                .round() as u8,
        }
    }

    pub fn mix(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self {
            r: (self.r as f32 * (1.0 - t) + other.r as f32 * t).round() as u8,
            g: (self.g as f32 * (1.0 - t) + other.g as f32 * t).round() as u8,
            b: (self.b as f32 * (1.0 - t) + other.b as f32 * t).round() as u8,
        }
    }

    pub fn luminance(self) -> f32 {
        (0.299 * self.r as f32 + 0.587 * self.g as f32 + 0.114 * self.b as f32) / 255.0
    }

    pub fn contrast_text(self) -> Self {
        if self.luminance() > 0.54 {
            Self::from_hex(0x14161A)
        } else {
            Self::from_hex(0xF6F7FA)
        }
    }
}

impl Serialize for RgbColor {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_hex_string())
    }
}

impl<'de> Deserialize<'de> for RgbColor {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        Self::parse_hex(&s)
            .ok_or_else(|| serde::de::Error::custom(format!("invalid hex color: {s}")))
    }
}

/// Physical 3D cassette shell architectures (matches `CassetteDesign.ShellStyle`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ShellStyle {
    Standard,
    WideWindow,
    OvalWindow,
    CrystalClear,
    SmokedClear,
}

impl ShellStyle {
    pub fn is_translucent(self) -> bool {
        matches!(self, Self::CrystalClear | Self::SmokedClear)
    }
}

/// Sticker geometry mounted onto the shell (matches `CassetteDesign.LabelShape`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LabelShape {
    Full,
    MinimalOval,
    CenterBand,
    TopStrip,
}

/// Built-in cassette design presets (original 12 match Java's `CassetteDesign` enum names,
/// plus 10 additional vintage/studio/art editions).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CassetteDesign {
    Basic,
    Rainbow,
    Plain,
    Chrome90,
    GoldStudio,
    Diagonal90,
    TechGrid,
    Neon90,
    MetalPro,
    Sunburst90,
    CrystalClear,
    Panorama80,
    MaxellGold,
    TdkClassic,
    SonyTriband,
    BasfRetro70,
    FujiWave,
    BauhausGeo,
    Vaporwave84,
    BlueprintLab,
    StudioMaster,
    CyberGlass,
}

impl CassetteDesign {
    pub const ALL: &'static [Self] = &[
        Self::Basic,
        Self::Rainbow,
        Self::Plain,
        Self::Chrome90,
        Self::GoldStudio,
        Self::Diagonal90,
        Self::TechGrid,
        Self::Neon90,
        Self::MetalPro,
        Self::Sunburst90,
        Self::CrystalClear,
        Self::Panorama80,
        Self::MaxellGold,
        Self::TdkClassic,
        Self::SonyTriband,
        Self::BasfRetro70,
        Self::FujiWave,
        Self::BauhausGeo,
        Self::Vaporwave84,
        Self::BlueprintLab,
        Self::StudioMaster,
        Self::CyberGlass,
    ];

    pub fn from_java_name(name: &str) -> Self {
        match name {
            "BASIC" => Self::Basic,
            "RAINBOW" => Self::Rainbow,
            "PLAIN" => Self::Plain,
            "CHROME_90" => Self::Chrome90,
            "GOLD_STUDIO" => Self::GoldStudio,
            "DIAGONAL_90" => Self::Diagonal90,
            "TECH_GRID" => Self::TechGrid,
            "NEON_90" => Self::Neon90,
            "METAL_PRO" => Self::MetalPro,
            "SUNBURST_90" => Self::Sunburst90,
            "CRYSTAL_CLEAR" => Self::CrystalClear,
            "PANORAMA_80" => Self::Panorama80,
            "MAXELL_GOLD" => Self::MaxellGold,
            "TDK_CLASSIC" => Self::TdkClassic,
            "SONY_TRIBAND" => Self::SonyTriband,
            "BASF_RETRO_70" => Self::BasfRetro70,
            "FUJI_WAVE" => Self::FujiWave,
            "BAUHAUS_GEO" => Self::BauhausGeo,
            "VAPORWAVE_84" => Self::Vaporwave84,
            "BLUEPRINT_LAB" => Self::BlueprintLab,
            "STUDIO_MASTER" => Self::StudioMaster,
            "CYBER_GLASS" => Self::CyberGlass,
            _ => Self::Basic,
        }
    }

    pub fn java_name(self) -> &'static str {
        match self {
            Self::Basic => "BASIC",
            Self::Rainbow => "RAINBOW",
            Self::Plain => "PLAIN",
            Self::Chrome90 => "CHROME_90",
            Self::GoldStudio => "GOLD_STUDIO",
            Self::Diagonal90 => "DIAGONAL_90",
            Self::TechGrid => "TECH_GRID",
            Self::Neon90 => "NEON_90",
            Self::MetalPro => "METAL_PRO",
            Self::Sunburst90 => "SUNBURST_90",
            Self::CrystalClear => "CRYSTAL_CLEAR",
            Self::Panorama80 => "PANORAMA_80",
            Self::MaxellGold => "MAXELL_GOLD",
            Self::TdkClassic => "TDK_CLASSIC",
            Self::SonyTriband => "SONY_TRIBAND",
            Self::BasfRetro70 => "BASF_RETRO_70",
            Self::FujiWave => "FUJI_WAVE",
            Self::BauhausGeo => "BAUHAUS_GEO",
            Self::Vaporwave84 => "VAPORWAVE_84",
            Self::BlueprintLab => "BLUEPRINT_LAB",
            Self::StudioMaster => "STUDIO_MASTER",
            Self::CyberGlass => "CYBER_GLASS",
        }
    }

    pub fn num_label_colors(self) -> usize {
        match self {
            Self::Basic => 1,
            _ => 2,
        }
    }

    pub fn shell_style(self) -> ShellStyle {
        match self {
            Self::Basic
            | Self::Rainbow
            | Self::Plain
            | Self::Diagonal90
            | Self::Neon90
            | Self::Sunburst90
            | Self::TdkClassic
            | Self::SonyTriband
            | Self::BasfRetro70
            | Self::BauhausGeo => ShellStyle::Standard,
            Self::Chrome90 | Self::MaxellGold | Self::FujiWave => ShellStyle::WideWindow,
            Self::GoldStudio | Self::Panorama80 | Self::StudioMaster => ShellStyle::OvalWindow,
            Self::TechGrid | Self::Vaporwave84 => ShellStyle::SmokedClear,
            Self::MetalPro | Self::CrystalClear | Self::BlueprintLab | Self::CyberGlass => {
                ShellStyle::CrystalClear
            }
        }
    }

    pub fn label_shape(self) -> LabelShape {
        match self {
            Self::Basic
            | Self::Rainbow
            | Self::Plain
            | Self::Chrome90
            | Self::Diagonal90
            | Self::Neon90
            | Self::Sunburst90
            | Self::MaxellGold
            | Self::TdkClassic
            | Self::SonyTriband
            | Self::BasfRetro70
            | Self::FujiWave
            | Self::BauhausGeo => LabelShape::Full,
            Self::GoldStudio | Self::Panorama80 | Self::StudioMaster => LabelShape::MinimalOval,
            Self::TechGrid | Self::MetalPro | Self::Vaporwave84 | Self::BlueprintLab => {
                LabelShape::CenterBand
            }
            Self::CrystalClear | Self::CyberGlass => LabelShape::TopStrip,
        }
    }
}

impl fmt::Display for CassetteDesign {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.java_name())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CassetteDesignModel {
    pub design: CassetteDesign,
    pub case_color: RgbColor,
    /// Optional custom case translucency (`0.0` = opaque, `1.0` = crystal clear). `None` uses the preset default.
    pub case_translucency: Option<f32>,
    pub label_colors: Vec<RgbColor>,
    pub spool_color: RgbColor,
    pub text_color: RgbColor,
    pub header_font_family: String,
    pub body_text_font_family: String,
}

impl Default for CassetteDesignModel {
    fn default() -> Self {
        Self::random_preset(0)
    }
}

impl CassetteDesignModel {
    /// Rich bank of 36 curated retro palettes: `(case_color, label0, label1, spool, text)`.
    const CURATED_PALETTES: &'static [(u32, u32, u32, u32, u32)] = &[
        (0x22252A, 0xE8901C, 0xF5F1E6, 0xEAEAEA, 0x16181C), // Amber Chrome
        (0x24262B, 0xF4EFE2, 0x2B2D34, 0xF0F0F0, 0x1C1E22), // Classic Cream
        (0x9FB7CF, 0x2A78D4, 0xF4F6FA, 0xF2F2F2, 0x181B20), // Ice Crystal Blue
        (0x1D1E22, 0xD4AF37, 0x2A2416, 0xF2E3B6, 0x191712), // Studio Gold
        (0x303640, 0x22A88B, 0x181C22, 0xE6EAEF, 0xF4F7FA), // Smoked Teal
        (0x2A2320, 0xE8B42E, 0xB83228, 0xF2EFE9, 0x1B1412), // Sunburst Warm
        (0x8F9BA8, 0xD6453A, 0x1D2128, 0xECEFF4, 0xF6F7FA), // Metal Crimson
        (0x282C34, 0x3E7BD6, 0xE67E22, 0xEFEFEF, 0x1A1D24), // Cobalt Panorama
        (0x202226, 0xD94E4E, 0xF0E6D2, 0xF0F0F0, 0x181A1E), // Crimson Diagonal
        (0x1A1B24, 0xFF3385, 0x00D4FF, 0xF5F5F5, 0xF4F4FA), // Synthwave Neon
        (0x3B2F2F, 0xEDE0C8, 0xC85A32, 0xF4EDE0, 0x1E1714), // Vintage Espresso
        (0x1F352E, 0xE5C158, 0xF2EFE8, 0xEFECE4, 0x14201B), // Racing Green
        (0x36263A, 0xE06D94, 0xF3E9F5, 0xF0EAF2, 0x1F1622), // Plum Retro
        (0x1D2B3A, 0x4CB5AE, 0xE8F1F2, 0xEAEFF2, 0x12202B), // Midnight Cyan
        (0x4A2525, 0xF2A65A, 0xFAF3E8, 0xF5EFE6, 0x261515), // Burgundy Sunset
        (0x2B303A, 0x7EB77F, 0xEFF5EE, 0xE8ECE8, 0x18211A), // Mint Studio
        (0x7C8FA6, 0xE07A5F, 0xF4F1DE, 0xF7F5EE, 0x262933), // Terracotta Clear
        (0x262421, 0xC9A227, 0xEFE7D3, 0xEDE6D6, 0x1A1814), // Ochre Brass
        (0x1E2030, 0x9D6BFF, 0x38BDF8, 0xEDEFF8, 0xF5F7FF), // Violet Electric
        (0x3A322C, 0xD9822B, 0xF7EBD9, 0xF2EAE0, 0x1E1915), // Burnt Orange
        (0x212936, 0xE63946, 0xF1FAEE, 0xEDF2F4, 0x141B24), // Hi-Fi Red
        (0x33383B, 0x56CFE1, 0x1E2226, 0xE0F4F7, 0xF2F8FA), // Glacier Grid
        (0x3D2B1F, 0xF4D35E, 0xFAF0CA, 0xF5EED8, 0x211710), // Honey Tape
        (0x252830, 0xF77F00, 0xEAE2B7, 0xF2EFE6, 0x181A1F), // Tangerine 80s
        (0x181A1E, 0xE0B341, 0x252830, 0xF0DFB0, 0x17181B), // Maxell XLII Black/Gold
        (0x202634, 0x1F75FE, 0xF6F7FB, 0xF0F3F8, 0x141A26), // TDK Dynamic Cobalt
        (0x2B282A, 0xE64833, 0xF5B700, 0xF2EFEA, 0x1A181A), // Sony HF-S Triband
        (0x352E28, 0xD95D39, 0xF4EDE1, 0xEEE6D8, 0x211A16), // BASF 70s Vermilion
        (0x1E292E, 0x00A896, 0x028090, 0xEAF6F5, 0x122226), // Fuji Aqua Wave
        (0x262626, 0xD62828, 0x003049, 0xF5F2EB, 0x1A1A1A), // Bauhaus Primary
        (0x2E2240, 0xFF4D9D, 0x29E7CD, 0xF2E9FF, 0xFAF4FF), // Vaporwave Sunset
        (0x6D8FB0, 0x1B5EA8, 0xEBF3FA, 0xEEF5FC, 0x0E2238), // Blueprint Cyanotype
        (0xC2C8D0, 0xC83232, 0x2B3038, 0xE4E8EE, 0x1A1C20), // Broadcast Aluminum
        (0x88A8B8, 0x00C2D1, 0xFF5E7E, 0xEDF8FA, 0xF4FAFC), // Cyber Aqua Glass
        (0x47332A, 0x8AB17D, 0xF4E8C1, 0xF2ECD8, 0x1D2118), // Olive Vintage
        (0x232533, 0xF26419, 0x33658A, 0xF0ECE4, 0x181B24), // Retro Studio Orange/Blue
    ];

    /// Picks a distinct design & color palette not yet used (or least used) among `existing`,
    /// cycling across all 22 `CassetteDesign` architectures and 36 curated retro palettes.
    pub fn next_distinct(existing: &[&CassetteDesignModel]) -> Self {
        let base_order: &[CassetteDesign] = &[
            CassetteDesign::Chrome90,
            CassetteDesign::MaxellGold,
            CassetteDesign::Rainbow,
            CassetteDesign::TdkClassic,
            CassetteDesign::CrystalClear,
            CassetteDesign::SonyTriband,
            CassetteDesign::GoldStudio,
            CassetteDesign::Vaporwave84,
            CassetteDesign::TechGrid,
            CassetteDesign::FujiWave,
            CassetteDesign::Sunburst90,
            CassetteDesign::BauhausGeo,
            CassetteDesign::MetalPro,
            CassetteDesign::BlueprintLab,
            CassetteDesign::Panorama80,
            CassetteDesign::BasfRetro70,
            CassetteDesign::Diagonal90,
            CassetteDesign::StudioMaster,
            CassetteDesign::Neon90,
            CassetteDesign::CyberGlass,
            CassetteDesign::Basic,
            CassetteDesign::Plain,
        ];

        let last_design = existing.last().map(|d| d.design);
        let mut best_design = base_order[0];
        let mut best_count = usize::MAX;
        for &d in base_order {
            let count = existing.iter().filter(|e| e.design == d).count();
            let penalty = usize::from(Some(d) == last_design);
            let score = count * 2 + penalty;
            if score < best_count {
                best_count = score;
                best_design = d;
            }
        }

        let palettes = Self::CURATED_PALETTES;
        let start_idx = existing.len() % palettes.len();
        let mut chosen = palettes[start_idx];
        for step in 0..palettes.len() {
            let cand = palettes[(start_idx + step) % palettes.len()];
            let cand_case = RgbColor::from_hex(cand.0);
            let cand_l0 = RgbColor::from_hex(cand.1);
            let duplicate = existing
                .iter()
                .any(|e| e.case_color == cand_case && e.label_color(0) == cand_l0);
            if !duplicate {
                chosen = cand;
                break;
            }
        }

        let (case_c, l0, l1, spool_c, text_c) = chosen;
        Self {
            design: best_design,
            case_color: RgbColor::from_hex(case_c),
            case_translucency: None,
            label_colors: vec![RgbColor::from_hex(l0), RgbColor::from_hex(l1)],
            spool_color: RgbColor::from_hex(spool_c),
            text_color: RgbColor::from_hex(text_c),
            header_font_family: "Arial".to_string(),
            body_text_font_family: "Arial".to_string(),
        }
    }

    /// Re-initializes the current cassette design to a randomly selected DIFFERENT `CassetteDesign`
    /// and a fresh, harmonious color palette (guaranteeing both design and colors change).
    pub fn randomize_different(&self) -> Self {
        let mut rng = next_random_u64();

        // Pick a different CassetteDesign across all variants
        let candidates: Vec<CassetteDesign> = CassetteDesign::ALL
            .iter()
            .copied()
            .filter(|&d| d != self.design)
            .collect();
        let design = candidates[(rng as usize) % candidates.len()];

        // Pick a curated palette whose (case_color, label0) differs from current colors
        rng = splitmix64(rng);
        let palettes = Self::CURATED_PALETTES;
        let start = (rng as usize) % palettes.len();
        let mut chosen = palettes[start];
        for step in 0..palettes.len() {
            let cand = palettes[(start + step) % palettes.len()];
            let c_case = RgbColor::from_hex(cand.0);
            let c_l0 = RgbColor::from_hex(cand.1);
            if c_case != self.case_color || c_l0 != self.label_color(0) {
                chosen = cand;
                break;
            }
        }

        // For translucent shell designs, optionally tint the crystal/smoked shell cleanly
        let (mut case_c, l0, l1, spool_c, text_c) = chosen;
        if design.shell_style() == ShellStyle::CrystalClear {
            const CRYSTAL_SHELLS: &[u32] = &[
                0xA4BCD4, 0x94B0C2, 0xB8C6D4, 0x8AA6B8, 0x9CB2A4, 0xB4A4C2, 0xC4B49A, 0x8CA0B6,
            ];
            rng = splitmix64(rng);
            let tint = CRYSTAL_SHELLS[(rng as usize) % CRYSTAL_SHELLS.len()];
            if RgbColor::from_hex(case_c).luminance() < 0.35 {
                case_c = tint;
            }
        }

        // Optionally swap label0/label1 on 2-color designs for extra variety when contrasting well
        rng = splitmix64(rng);
        let (label0, label1) = if (rng & 3) == 0 && design.num_label_colors() > 1 {
            (RgbColor::from_hex(l1), RgbColor::from_hex(l0))
        } else {
            (RgbColor::from_hex(l0), RgbColor::from_hex(l1))
        };

        Self {
            design,
            case_color: RgbColor::from_hex(case_c),
            case_translucency: None,
            label_colors: vec![label0, label1],
            spool_color: RgbColor::from_hex(spool_c),
            text_color: RgbColor::from_hex(text_c),
            header_font_family: self.header_font_family.clone(),
            body_text_font_family: self.body_text_font_family.clone(),
        }
    }

    /// Deterministic pleasant preset palettes for newly created cassettes.
    pub fn random_preset(seed: usize) -> Self {
        let palettes: &[(CassetteDesign, u32, u32, u32, u32, u32)] = &[
            (CassetteDesign::Chrome90, 0x22252A, 0xE8901C, 0xF5F1E6, 0xEAEAEA, 0x16181C),
            (CassetteDesign::Rainbow, 0x24262B, 0xF4EFE2, 0x2B2D34, 0xF0F0F0, 0x1C1E22),
            (CassetteDesign::CrystalClear, 0xB8C7D6, 0x2A78D4, 0xF4F6FA, 0xF2F2F2, 0x181B20),
            (CassetteDesign::GoldStudio, 0x1D1E22, 0xD4AF37, 0x2A2416, 0xF2E3B6, 0x191712),
            (CassetteDesign::TechGrid, 0x363A42, 0x22A88B, 0x181C22, 0xE6EAEF, 0xF4F7FA),
            (CassetteDesign::Sunburst90, 0x2A2320, 0xE8B42E, 0xB83228, 0xF2EFE9, 0x1B1412),
            (CassetteDesign::MetalPro, 0x8F9BA8, 0xD6453A, 0x1D2128, 0xECEFF4, 0xF6F7FA),
            (CassetteDesign::Panorama80, 0x282C34, 0x3E7BD6, 0xE67E22, 0xEFEFEF, 0x1A1D24),
            (CassetteDesign::Diagonal90, 0x202226, 0xD94E4E, 0xF0E6D2, 0xF0F0F0, 0x181A1E),
            (CassetteDesign::Neon90, 0x1A1B24, 0xFF3385, 0x00D4FF, 0xF5F5F5, 0xF4F4FA),
        ];
        let (design, case_c, l0, l1, spool_c, text_c) = palettes[seed % palettes.len()];
        Self {
            design,
            case_color: RgbColor::from_hex(case_c),
            case_translucency: None,
            label_colors: vec![RgbColor::from_hex(l0), RgbColor::from_hex(l1)],
            spool_color: RgbColor::from_hex(spool_c),
            text_color: RgbColor::from_hex(text_c),
            header_font_family: "Arial".to_string(),
            body_text_font_family: "Arial".to_string(),
        }
    }

    /// Effective shell translucency (`0.0` = opaque, `1.0` = crystal clear).
    pub fn effective_translucency(&self) -> f32 {
        if let Some(t) = self.case_translucency {
            t.clamp(0.0, 1.0)
        } else {
            match self.design.shell_style() {
                ShellStyle::CrystalClear => 0.72,
                ShellStyle::SmokedClear => 0.48,
                _ => 0.0,
            }
        }
    }

    /// Shell material alpha derived from `effective_translucency()` (`1.0` opaque down to `0.22` clear).
    pub fn shell_alpha(&self) -> f32 {
        let t = self.effective_translucency();
        if t <= 0.01 {
            1.0
        } else {
            (1.0 - t * 0.78).clamp(0.22, 1.0)
        }
    }

    pub fn label_color(&self, idx: usize) -> RgbColor {
        self.label_colors
            .get(idx)
            .copied()
            .or_else(|| self.label_colors.first().copied())
            .unwrap_or(RgbColor::WHITE)
    }

    pub fn trapezoid_color(&self) -> RgbColor {
        self.case_color.scale(0.86)
    }
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

fn next_random_u64() -> u64 {
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x517C_C1B7_2722_0A95);
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    splitmix64(nanos ^ seq.wrapping_mul(0xD6E8_FEB8_6659_FD93))
}
