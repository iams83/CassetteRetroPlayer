#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod media_keys;
mod ui;

use app::{CassetteRetroApp, LaunchOptions};
use clap::Parser;
use std::path::PathBuf;

static APP_ICON_PNG: &[u8] = include_bytes!("../../../assets/icons/cassette.png");

#[derive(Debug, Parser)]
#[command(name = "cassette-retro-player", version, about = "Cassette Retro Player (Rust)")]
struct Cli {
    /// UI language override (en, de, es)
    #[arg(long, env = "CASSETTE_LANGUAGE")]
    lang: Option<String>,

    /// Mechanism & button-click volume percentage (0..100)
    #[arg(long, env = "CASSETTE_MECHANIC_VOLUME")]
    mechanic_volume: Option<u8>,

    /// Folder for audio recordings
    #[arg(long, env = "CASSETTE_RECORD_FOLDER")]
    record_folder: Option<PathBuf>,

    /// Automatic recording stop limit in minutes
    #[arg(long, default_value_t = 60, env = "CASSETTE_RECORD_MAXMINUTES")]
    record_max_minutes: u64,

    /// Disable OS media keys integration
    #[arg(long)]
    no_media_keys: bool,

    /// External tape simulation scripts folder (band-an / band-aus)
    #[arg(long, env = "CASSETTE_TAPEMACHINE")]
    tapemachine: Option<PathBuf>,

    /// Disable all audio output (for testing)
    #[arg(long)]
    silent: bool,
}

fn load_window_icon() -> Option<egui::IconData> {
    let img = image::load_from_memory(APP_ICON_PNG).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .init();

    let cli = Cli::parse();
    let opts = LaunchOptions {
        silent: cli.silent,
        language: cli.lang,
        mechanic_volume: cli.mechanic_volume,
        record_folder: cli.record_folder,
        record_max_minutes: cli.record_max_minutes,
        media_keys: !cli.no_media_keys,
        tapemachine_dir: cli.tapemachine,
    };

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Cassette Retro Player")
        .with_inner_size([1080.0, 760.0])
        .with_min_inner_size([640.0, 480.0])
        .with_drag_and_drop(true);
    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(icon);
    }

    let native_options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };

    eframe::run_native(
        "Cassette Retro Player",
        native_options,
        Box::new(move |cc| Ok(Box::new(CassetteRetroApp::new(cc, opts)))),
    )
}
