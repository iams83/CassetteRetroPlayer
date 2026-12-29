use crate::media_keys::{MediaKeyAction, MediaKeysBridge};
use crate::ui::case_overlay::{CaseOverlayAction, show_case_overlay};
use crate::ui::content_editor::{ContentEditorAction, show_content_editor};
use crate::ui::deck_panel::{DeckPanelState, DeckUiAction, show_deck_panel};
use crate::ui::design_editor::{DesignEditorAction, DesignEditorState, show_design_editor};
use crate::ui::gpu_bridge::GpuCassetteBridge;
use crate::ui::library_view::{LibraryUiAction, ShelfDragState, show_library_view};
use crate::ui::search_modal::{SearchModalState, show_search_modal};
use crp_audio::{
    AudioCommand, AudioEngine, AudioEvent, AudioRecorder, LoudnessManager, MechanicSound,
    probe_track_metadata,
};
use crp_core::i18n::{Language, tr};
use crp_core::model::track::{is_audio_file, is_playlist_file};
use crp_core::model::{
    AutoReverse, Cassette, CassetteDesignModel, CassetteLibrary, DeckSettings, Side, Track,
    TrackMetadata, TransportStatus,
};
use crp_core::playlist::{
    cassette_name_from_playlist, collect_all_audio_in_dir, collect_folder_cassettes,
    find_other_side_playlist, read_playlist,
};
use crp_core::relocator::{apply_relocations, list_missing_files, search_relocations};
use crp_core::storage::{ConfigStore, LibraryStorage};
use crp_render3d::export_obj_mtl;
use egui::{Color32, Context, Key, Pos2, Rect, RichText, Sense, Vec2};
use std::collections::HashSet;
use std::f32::consts::{PI, TAU};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const FLIP_DURATION_SECS: f32 = 0.62;

pub struct LaunchOptions {
    pub silent: bool,
    pub language: Option<String>,
    pub mechanic_volume: Option<u8>,
    pub record_folder: Option<PathBuf>,
    pub record_max_minutes: u64,
    pub media_keys: bool,
}

enum ActiveView {
    Library,
    Player,
    DesignEditor(DesignEditorState),
    ContentEditor { cassette_index: usize },
}

struct FlipAnim {
    outgoing_side: Side,
    started_at: Instant,
    resume_play: bool,
}

pub struct CassetteRetroApp {
    library: CassetteLibrary,
    storage: LibraryStorage,
    config_store: ConfigStore,
    settings: DeckSettings,
    lang: Language,
    view: ActiveView,
    status: TransportStatus,
    paused: bool,
    case_shown: bool,
    reversals_since_play: u32,
    search_target_frame: Option<u32>,
    rotation: f32,
    last_frame_time: Instant,
    flip_anim: Option<FlipAnim>,
    player_orbit_yaw: f32,
    player_orbit_pitch: f32,
    player_orbit_returning: bool,

    audio: AudioEngine,
    loudness: LoudnessManager,
    recorder: AudioRecorder,
    rec_start_seconds: Option<f64>,
    record_folder: Option<PathBuf>,
    media_keys: MediaKeysBridge,

    gpu: Option<GpuCassetteBridge>,
    deck_ui: DeckPanelState,
    search_modal: SearchModalState,
    status_banner: Option<(String, Instant)>,
    missing_count: usize,
    shelf_filter: String,
    focus_shelf_filter: bool,
    library_list_shown: bool,
    shelf_selected: Option<usize>,
    shelf_drag: ShelfDragState,
    content_editor_pointer_side: Option<Side>,
    obj_export_dialog: Option<PathBuf>,
}

impl CassetteRetroApp {
    pub fn new(cc: &eframe::CreationContext<'_>, opts: LaunchOptions) -> Self {
        let config_store = ConfigStore::new(ConfigStore::default_path());
        let mut settings = config_store.load();
        if let Some(mv) = opts.mechanic_volume {
            settings.mechanic_volume = mv.min(100);
        }
        if let Some(ref lang_code) = opts.language {
            settings.language = lang_code.clone();
        }
        let lang = Language::from_code(&settings.language);

        let mut storage = LibraryStorage::new(LibraryStorage::default_path());
        let report = storage.load(probe_track_metadata);
        let library = report.library;
        let missing_count = list_missing_files(&library.cassettes).len();

        let loudness = LoudnessManager::start();
        if settings.levelling {
            let all_paths: Vec<PathBuf> = library
                .cassettes
                .iter()
                .flat_map(|c| {
                    c.side_a
                        .audio_tracks()
                        .chain(c.side_b.audio_tracks())
                        .map(|m| m.file.clone())
                })
                .collect();
            loudness.queue_many(all_paths);
        }

        let audio = AudioEngine::start(
            opts.silent,
            settings.master_volume,
            settings.mechanic_volume,
            settings.mechanic_sounds,
            settings.tape_sound,
            settings.tape_type,
            settings.dolby_nr,
        );

        let gpu = cc.wgpu_render_state.as_ref().map(GpuCassetteBridge::new);
        let hwnd = extract_hwnd(cc);
        let media_keys = MediaKeysBridge::new(opts.media_keys, hwnd);

        let mut status_banner = None;
        if let Some(w) = report.warnings.first() {
            status_banner = Some((w.clone(), Instant::now() + Duration::from_secs(8)));
        }

        // Configure sleek dark retro theme
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::from_rgb(24, 26, 30);
        visuals.window_fill = Color32::from_rgb(30, 33, 39);
        cc.egui_ctx.set_visuals(visuals);

        Self {
            library,
            storage,
            config_store,
            settings,
            lang,
            view: ActiveView::Library,
            status: TransportStatus::Menu,
            paused: false,
            case_shown: false,
            reversals_since_play: 0,
            search_target_frame: None,
            rotation: 0.0,
            last_frame_time: Instant::now(),
            flip_anim: None,
            player_orbit_yaw: 0.0,
            player_orbit_pitch: 0.0,
            player_orbit_returning: false,
            audio,
            loudness,
            recorder: AudioRecorder::new(opts.record_max_minutes),
            rec_start_seconds: None,
            record_folder: opts.record_folder,
            media_keys,
            gpu,
            deck_ui: DeckPanelState::default(),
            search_modal: SearchModalState::default(),
            status_banner,
            missing_count,
            shelf_filter: String::new(),
            focus_shelf_filter: false,
            library_list_shown: false,
            shelf_selected: None,
            shelf_drag: ShelfDragState::default(),
            content_editor_pointer_side: None,
            obj_export_dialog: None,
        }
    }

    fn show_banner(&mut self, msg: impl Into<String>) {
        self.status_banner = Some((msg.into(), Instant::now() + Duration::from_secs(6)));
    }

    fn save_library(&mut self) {
        if let Err(e) = self.storage.save(&self.library) {
            self.show_banner(format!("Could not save library: {e}"));
        }
    }

    fn save_settings(&self) {
        let _ = self.config_store.save(&self.settings);
    }

    fn load_cassette(&mut self, index: usize) {
        if index >= self.library.cassettes.len() {
            return;
        }
        self.stop_transport(false);
        self.flip_anim = None;
        self.player_orbit_yaw = 0.0;
        self.player_orbit_pitch = 0.0;
        self.player_orbit_returning = false;
        self.paused = false;
        self.audio.send(AudioCommand::SetPaused(false));
        self.library.current_index = Some(index);
        self.deck_ui.counter_zero = 0.0;
        self.status = TransportStatus::Stop;
        self.view = ActiveView::Player;
        self.case_shown = false;
        self.audio.send(AudioCommand::PlayMechanic(MechanicSound::Insert));
        self.media_keys.set_playback(false, false);
    }

    fn start_playback(&mut self) {
        let Some(cassette) = self.library.current_mut() else {
            return;
        };
        if self.recorder.is_recording() {
            self.finish_recording();
            return;
        }
        if self.status == TransportStatus::Play && self.paused {
            self.paused = false;
            self.audio.send(AudioCommand::SetPaused(false));
            self.media_keys.set_playback(true, false);
            return;
        }
        self.search_target_frame = None;
        self.audio.send(AudioCommand::SetWinding(false));

        // If already at the very end of the side, rewind to 0 so Play actually plays
        if cassette.current_frame() >= cassette.total_frame_count() && cassette.total_frame_count() > 0 {
            cassette.set_current_frame(0);
        }

        self.status = TransportStatus::Play;
        self.paused = false;
        self.audio.send(AudioCommand::SetPaused(false));
        self.reversals_since_play = 0;
        self.play_from_current_frame();
    }

    fn play_from_current_frame(&mut self) {
        let Some(cassette) = self.library.current_mut() else {
            return;
        };
        let side = cassette.current_side_mut();
        let Some((mut idx, _, mut local_frame)) = side.current_track().map(|(i, t, l)| (i, t.is_blank(), l)) else {
            self.auto_stop();
            return;
        };

        // Skip missing audio files cleanly while keeping their place on the tape
        loop {
            if idx >= side.tracks.len() {
                self.handle_side_end();
                return;
            }
            match &side.tracks[idx] {
                Track::Audio(meta) if meta.is_missing() => {
                    idx += 1;
                    local_frame = 0;
                    let next_start = side.track_start_frame(idx);
                    side.set_current_frame(next_start);
                    continue;
                }
                Track::Audio(meta) => {
                    let start_frame = side.track_start_frame(idx);
                    let frame_secs = meta.frame_seconds();
                    let start_secs = local_frame as f64 * frame_secs;
                    let clip_start_secs = meta.clip_start_seconds;
                    let clip_dur_secs = meta.track_length;
                    let gain = self.loudness.gain_or_queue(&meta.file, self.settings.levelling);
                    let path = meta.file.clone();
                    let title = meta.display_title();
                    let artist = meta.artist.clone();
                    let album = meta.album.clone();
                    let dur = meta.track_length;

                    self.audio.send(AudioCommand::PlayTrack {
                        path,
                        clip_start_seconds: clip_start_secs,
                        clip_duration_seconds: clip_dur_secs,
                        start_seconds: start_secs,
                        side_track_start_frame: start_frame,
                        frame_seconds: frame_secs,
                        loudness_gain: gain,
                    });
                    self.media_keys.set_metadata(&title, &artist, &album, Some(dur));
                    self.media_keys.set_playback(true, false);
                    return;
                }
                Track::Blank { total_frame_count } => {
                    let remaining_frames = total_frame_count.saturating_sub(local_frame);
                    if remaining_frames == 0 {
                        idx += 1;
                        local_frame = 0;
                        continue;
                    }
                    let start_frame = side.track_start_frame(idx).saturating_add(local_frame);
                    let frame_secs = crp_core::model::BLANK_FRAME_SECONDS;
                    let dur = remaining_frames as f64 * frame_secs;
                    self.audio.send(AudioCommand::PlayBlank {
                        duration_seconds: dur,
                        side_track_start_frame: start_frame,
                        frame_seconds: frame_secs,
                    });
                    self.media_keys.set_playback(true, false);
                    return;
                }
            }
        }
    }

    fn stop_transport(&mut self, play_click: bool) {
        if self.recorder.is_recording() {
            self.finish_recording();
            return;
        }
        self.search_target_frame = None;
        self.paused = false;
        self.audio.send(AudioCommand::SetPaused(false));
        if self.status != TransportStatus::Menu {
            self.status = TransportStatus::Stop;
        }
        self.audio.send(AudioCommand::SetWinding(false));
        self.audio.send(AudioCommand::Stop);
        if play_click {
            self.audio.send(AudioCommand::PlayMechanic(MechanicSound::KeyClick));
        }
        self.media_keys.set_playback(false, false);
        self.save_library();
    }

    fn auto_stop(&mut self) {
        self.search_target_frame = None;
        self.paused = false;
        self.audio.send(AudioCommand::SetPaused(false));
        self.status = TransportStatus::Stop;
        self.audio.send(AudioCommand::SetWinding(false));
        self.audio.send(AudioCommand::Stop);
        self.audio.send(AudioCommand::PlayMechanic(MechanicSound::AutoStop));
        self.media_keys.set_playback(false, false);
        self.save_library();
    }

    fn handle_side_end(&mut self) {
        let should_flip = match self.settings.auto_reverse {
            AutoReverse::Off => false,
            AutoReverse::Once => self.reversals_since_play == 0,
            AutoReverse::Loop => true,
        };
        if should_flip {
            self.reversals_since_play += 1;
            self.trigger_flip(true);
        } else {
            self.auto_stop();
        }
    }

    fn trigger_flip(&mut self, resume_play: bool) {
        let Some(cassette) = self.library.current_mut() else {
            return;
        };
        let outgoing = cassette.current_side;
        self.audio.send(AudioCommand::Stop);
        self.audio.send(AudioCommand::SetWinding(false));
        self.audio.send(AudioCommand::PlayMechanic(MechanicSound::Reverse));
        cassette.reverse();
        self.deck_ui.counter_zero = 0.0;
        self.status = TransportStatus::Stop;
        self.paused = false;
        self.audio.send(AudioCommand::SetPaused(false));
        self.player_orbit_returning = true;
        self.flip_anim = Some(FlipAnim {
            outgoing_side: outgoing,
            started_at: Instant::now(),
            resume_play,
        });
    }

    fn start_wind(&mut self, dir: TransportStatus, target_frame: Option<u32>) {
        if self.library.current().is_none() {
            return;
        }
        self.audio.send(AudioCommand::Stop);
        self.paused = false;
        self.audio.send(AudioCommand::SetPaused(false));
        self.status = dir;
        self.search_target_frame = target_frame;
        self.audio.send(AudioCommand::SetWinding(true));
        self.media_keys.set_playback(false, false);
    }

    fn start_track_search(&mut self, direction: i32) {
        let Some(cassette) = self.library.current() else {
            return;
        };
        if let Some(target) = cassette.track_search_target(direction) {
            let cur = cassette.current_frame();
            if target == cur {
                self.start_playback();
            } else if target > cur {
                self.start_wind(TransportStatus::Ffwd, Some(target));
            } else {
                self.start_wind(TransportStatus::Rwnd, Some(target));
            }
        }
    }

    fn toggle_recording(&mut self) {
        if self.recorder.is_recording() {
            self.finish_recording();
            return;
        }
        let Some((start_secs, write_protected)) = self
            .library
            .current()
            .map(|c| (c.current_side_ref().position_seconds(), c.write_protected))
        else {
            self.show_banner(tr(
                self.lang,
                "Load a cassette into the deck before recording.",
            ));
            return;
        };
        if write_protected {
            self.audio.send(AudioCommand::PlayMechanic(MechanicSound::Reject));
            self.show_banner(tr(
                self.lang,
                "Cassette is write-protected (disable read-only tab in Edit content)",
            ));
            return;
        }
        self.stop_transport(false);
        match self
            .recorder
            .start(self.settings.record_source, self.record_folder.clone())
        {
            Ok(path) => {
                self.rec_start_seconds = Some(start_secs);
                let src = match self.settings.record_source {
                    crp_core::model::RecordSource::System => "System audio",
                    crp_core::model::RecordSource::Microphone => "Microphone",
                    crp_core::model::RecordSource::SystemAndMic => "System + Mic",
                };
                self.show_banner(format!("Recording ({src}) to {}", path.display()));
            }
            Err(err) => {
                self.rec_start_seconds = None;
                self.show_banner(format!("Recording failed: {err}"));
            }
        }
    }

    fn finish_recording(&mut self) {
        let Some(path) = self.recorder.stop() else {
            self.rec_start_seconds = None;
            return;
        };
        let Some(c_idx) = self.library.current_index else {
            self.rec_start_seconds = None;
            return;
        };
        let start_secs = self.rec_start_seconds.take().unwrap_or_else(|| {
            self.library
                .cassettes
                .get(c_idx)
                .map(|c| c.current_side_ref().position_seconds())
                .unwrap_or(0.0)
        });
        let meta = probe_track_metadata(&path)
            .unwrap_or_else(|| TrackMetadata::fallback_from_path(path.clone()));
        let title = meta.display_title();
        if let Some(cassette) = self.library.cassettes.get_mut(c_idx) {
            let side_id = cassette.current_side;
            // Overwrite non-destructively right at `start_secs` on the tape timeline!
            cassette.overwrite_recording_at(side_id, start_secs, meta);
            let side = cassette.side_mut(side_id);
            if side.body_text.trim().is_empty() {
                side.body_text = title;
            } else if !side.body_text.contains(&title) {
                side.body_text = format!("{} - {}", side.body_text.trim(), title);
            }
            if let Some(gpu) = self.gpu.as_mut() {
                gpu.invalidate_cassette(c_idx);
            }
        }
        self.save_library();
        self.show_banner(format!("Recorded onto tape: {}", path.display()));
    }

    fn next_distinct_design(&self) -> CassetteDesignModel {
        let existing: Vec<&CassetteDesignModel> =
            self.library.cassettes.iter().map(|c| &c.design).collect();
        CassetteDesignModel::next_distinct(&existing)
    }

    fn handle_dropped_paths(&mut self, paths: Vec<PathBuf>, add_to_editor_side: Option<(usize, Side)>) {
        if paths.is_empty() {
            return;
        }
        if let Some((c_idx, side_id)) = add_to_editor_side {
            let mut added_metas = Vec::new();
            for p in paths {
                if p.is_dir() {
                    for f in collect_all_audio_in_dir(&p) {
                        if let Some(m) = probe_track_metadata(&f) {
                            added_metas.push(m);
                        }
                    }
                } else if is_playlist_file(&p) {
                    if let Ok((files, _)) = read_playlist(&p) {
                        for f in files {
                            if let Some(m) = probe_track_metadata(&f) {
                                added_metas.push(m);
                            }
                        }
                    }
                } else if p.is_file() && is_audio_file(&p) {
                    if let Some(m) = probe_track_metadata(&p) {
                        added_metas.push(m);
                    }
                }
            }
            if !added_metas.is_empty() {
                if let Some(c) = self.library.cassettes.get_mut(c_idx) {
                    let side = c.side_mut(side_id);
                    for m in &added_metas {
                        self.loudness.gain_or_queue(&m.file, self.settings.levelling);
                        side.tracks.push(Track::Audio(m.clone()));
                    }
                    c.balance_blank_tape();
                    if let Some(gpu) = self.gpu.as_mut() {
                        gpu.invalidate_cassette(c_idx);
                    }
                }
                self.save_library();
            }
            return;
        }

        // Standard library drop:
        // - Folders: each folder (or album subfolder) becomes its own cassette with a distinct design
        // - Paired playlists: one dual-side cassette with a distinct design
        // - Loose audio files: one cassette with a distinct design
        let mut done_playlists = HashSet::new();
        let mut loose_audio = Vec::new();
        let mut skipped_total = 0usize;
        let first_new_idx = self.library.cassettes.len();

        let mut created_folders = 0usize;
        let mut last_created_folder_name = String::new();

        for p in &paths {
            if p.is_dir() {
                let groups = collect_folder_cassettes(p);
                let mut folder_cassettes = Vec::new();
                for (folder_name, files) in groups {
                    let tracks: Vec<TrackMetadata> = files.iter().filter_map(|f| probe_track_metadata(f)).collect();
                    if !tracks.is_empty() {
                        let existing: Vec<&CassetteDesignModel> = self
                            .library
                            .cassettes
                            .iter()
                            .chain(folder_cassettes.iter())
                            .map(|c| &c.design)
                            .collect();
                        let design = CassetteDesignModel::next_distinct(&existing);
                        let mut c = Cassette::from_balanced_tracks(tracks, design);
                        if !folder_name.is_empty() {
                            if c.side_a.header_line.is_empty() || c.side_a.header_line == "Various Artists" {
                                c.side_a.header_line = folder_name.clone();
                            }
                            if c.side_b.header_line.is_empty() || c.side_b.header_line == "Various Artists" {
                                c.side_b.header_line = folder_name;
                            }
                        }
                        folder_cassettes.push(c);
                    }
                }
                if folder_cassettes.len() >= 2 {
                    let parent_name = p
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("New Folder")
                        .to_string();
                    if self
                        .library
                        .add_folder_with_cassettes(
                            parent_name.clone(),
                            folder_cassettes,
                            self.settings.library_columns,
                        )
                        .is_some()
                    {
                        created_folders += 1;
                        last_created_folder_name = parent_name;
                    }
                } else if let Some(c) = folder_cassettes.into_iter().next() {
                    self.library.add_to_shelf(c, self.settings.library_columns);
                }
            } else if p.is_file() && is_playlist_file(p) {
                let canon = p.canonicalize().unwrap_or_else(|_| p.clone());
                if !done_playlists.insert(canon) {
                    continue;
                }
                let other = find_other_side_playlist(p);
                let name = cassette_name_from_playlist(p);
                if let Some(other_path) = other {
                    let canon_other = other_path.canonicalize().unwrap_or_else(|_| other_path.clone());
                    done_playlists.insert(canon_other);
                    let is_a_first = p.file_name() < other_path.file_name();
                    let (pa, pb) = if is_a_first { (p, &other_path) } else { (&other_path, p) };
                    let (fa, sa) = read_playlist(pa).unwrap_or_default();
                    let (fb, sb) = read_playlist(pb).unwrap_or_default();
                    skipped_total += sa.len() + sb.len();
                    let ta: Vec<TrackMetadata> = fa.iter().filter_map(|f| probe_track_metadata(f)).collect();
                    let tb: Vec<TrackMetadata> = fb.iter().filter_map(|f| probe_track_metadata(f)).collect();
                    if !ta.is_empty() || !tb.is_empty() {
                        let design = self.next_distinct_design();
                        let mut c = Cassette::from_sides(ta, tb, design);
                        if !name.is_empty() {
                            c.side_a.header_line = name.clone();
                            c.side_b.header_line = name;
                        }
                        self.library.add_to_shelf(c, self.settings.library_columns);
                    }
                } else if let Ok((files, skipped)) = read_playlist(p) {
                    skipped_total += skipped.len();
                    let tracks: Vec<TrackMetadata> = files.iter().filter_map(|f| probe_track_metadata(f)).collect();
                    if !tracks.is_empty() {
                        let design = self.next_distinct_design();
                        let mut c = Cassette::from_balanced_tracks(tracks, design);
                        if !name.is_empty() {
                            c.side_a.header_line = name.clone();
                            c.side_b.header_line = name;
                        }
                        self.library.add_to_shelf(c, self.settings.library_columns);
                    }
                }
            } else if p.is_file() && is_audio_file(p) {
                loose_audio.push(p.clone());
            }
        }

        if !loose_audio.is_empty() {
            let tracks: Vec<TrackMetadata> = loose_audio.iter().filter_map(|f| probe_track_metadata(f)).collect();
            if !tracks.is_empty() {
                let design = self.next_distinct_design();
                let c = Cassette::from_balanced_tracks(tracks, design);
                self.library.add_to_shelf(c, self.settings.library_columns);
            }
        }

        let created = self.library.cassettes.len().saturating_sub(first_new_idx);
        if created > 0 {
            if self.settings.levelling {
                let paths: Vec<PathBuf> = self.library.cassettes[first_new_idx..]
                    .iter()
                    .flat_map(|c| {
                        c.side_a
                            .audio_tracks()
                            .chain(c.side_b.audio_tracks())
                            .map(|m| m.file.clone())
                    })
                    .collect();
                self.loudness.queue_many(paths);
            }
            self.missing_count = list_missing_files(&self.library.cassettes).len();
            self.save_library();
            let extra = if skipped_total > 0 {
                format!(" ({skipped_total} playlist entries skipped)")
            } else {
                String::new()
            };
            let msg = if created_folders == 1 {
                format!("Created folder '{last_created_folder_name}' ({created} cassettes){extra}")
            } else if created_folders > 1 {
                format!("Created {created_folders} folders ({created} cassettes){extra}")
            } else {
                format!("Created {created} cassette(s){extra}")
            };
            self.show_banner(msg);
        }
    }

    fn run_missing_files_relocator(&mut self) {
        let missing = list_missing_files(&self.library.cassettes);
        if missing.is_empty() {
            self.show_banner("Every file of every cassette is in its place.");
            return;
        }
        let Some(folder) = rfd::FileDialog::new()
            .set_title(format!("Folder to search for {} missing files", missing.len()))
            .pick_folder()
        else {
            return;
        };
        let res = search_relocations(&missing, &folder);
        let changed = apply_relocations(&mut self.library.cassettes, &res.found);
        self.missing_count = list_missing_files(&self.library.cassettes).len();
        if changed > 0 {
            self.save_library();
        }
        self.show_banner(format!(
            "{} of {} missing files found ({} tracks updated, {} ambiguous).",
            res.found.len(),
            missing.len(),
            changed,
            res.ambiguous.len()
        ));
    }

    fn export_current_editor_obj(&mut self, cassette_index: usize) {
        let Some(cassette) = self.library.cassettes.get(cassette_index) else {
            return;
        };
        let default_name = {
            let n = cassette.display_name();
            let clean: String = n
                .chars()
                .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
                .collect();
            if clean.is_empty() {
                "cassette.obj".to_string()
            } else {
                format!("{clean}.obj")
            }
        };
        let Some(obj_path) = rfd::FileDialog::new()
            .set_file_name(&default_name)
            .add_filter("Wavefront OBJ", &["obj"])
            .save_file()
        else {
            return;
        };

        let stem = obj_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("cassette");
        let side_a_name = format!("{stem}_sideA.png");
        let side_b_name = format!("{stem}_sideB.png");
        let side_a_path = obj_path.with_file_name(&side_a_name);
        let side_b_path = obj_path.with_file_name(&side_b_name);

        if let Some(gpu) = self.gpu.as_mut() {
            let mins = cassette.tape_length_minutes();
            let bmp_a = gpu.label_baker.bake_label(&cassette.design, &cassette.side_a, mins);
            let bmp_b = gpu.label_baker.bake_label(&cassette.design, &cassette.side_b, mins);
            let _ = image::save_buffer(
                &side_a_path,
                &bmp_a.rgba,
                bmp_a.width,
                bmp_a.height,
                image::ColorType::Rgba8,
            );
            let _ = image::save_buffer(
                &side_b_path,
                &bmp_b.rgba,
                bmp_b.width,
                bmp_b.height,
                image::ColorType::Rgba8,
            );
            if let Some(mesh) = gpu.cached_mesh(cassette_index) {
                match export_obj_mtl(mesh, &obj_path, Some(&side_a_name), Some(&side_b_name)) {
                    Ok(()) => {
                        self.obj_export_dialog = Some(obj_path);
                    }
                    Err(e) => self.show_banner(format!("OBJ export failed: {e}")),
                }
            }
        }
    }

    fn handle_deck_action(&mut self, action: DeckUiAction) {
        match action {
            DeckUiAction::Eject => {
                if self.recorder.is_recording() {
                    self.finish_recording();
                }
                let was_active = matches!(
                    self.status,
                    TransportStatus::Play | TransportStatus::Rwnd | TransportStatus::Ffwd
                ) || self.paused;
                self.flip_anim = None;
                self.player_orbit_yaw = 0.0;
                self.player_orbit_pitch = 0.0;
                self.player_orbit_returning = false;
                self.stop_transport(was_active);
                self.paused = false;
                self.audio.send(AudioCommand::SetPaused(false));
                self.audio.send(AudioCommand::PlayMechanic(MechanicSound::Eject));
                self.status = TransportStatus::Menu;
                self.case_shown = false;
                self.view = ActiveView::Library;
            }
            DeckUiAction::Stop => self.stop_transport(true),
            DeckUiAction::Play => {
                self.audio.send(AudioCommand::PlayMechanic(MechanicSound::KeyClick));
                self.start_playback();
            }
            DeckUiAction::Pause => {
                self.audio.send(AudioCommand::PlayMechanic(MechanicSound::KeyClick));
                match self.status {
                    TransportStatus::Play => {
                        self.paused = !self.paused;
                        self.audio.send(AudioCommand::SetPaused(self.paused));
                        self.media_keys.set_playback(true, self.paused);
                    }
                    TransportStatus::Rwnd | TransportStatus::Ffwd => {
                        self.paused = !self.paused;
                        self.audio.send(AudioCommand::SetWinding(!self.paused));
                    }
                    _ => {}
                }
            }
            DeckUiAction::Rewind => {
                self.audio.send(AudioCommand::PlayMechanic(MechanicSound::KeyClick));
                if self.status == TransportStatus::Rwnd && self.paused {
                    self.paused = false;
                    self.audio.send(AudioCommand::SetWinding(true));
                } else if self.status == TransportStatus::Rwnd {
                    self.stop_transport(false);
                } else {
                    self.start_wind(TransportStatus::Rwnd, None);
                }
            }
            DeckUiAction::Ffwd => {
                self.audio.send(AudioCommand::PlayMechanic(MechanicSound::KeyClick));
                if self.status == TransportStatus::Ffwd && self.paused {
                    self.paused = false;
                    self.audio.send(AudioCommand::SetWinding(true));
                } else if self.status == TransportStatus::Ffwd {
                    self.stop_transport(false);
                } else {
                    self.start_wind(TransportStatus::Ffwd, None);
                }
            }
            DeckUiAction::Reverse => {
                self.audio.send(AudioCommand::PlayMechanic(MechanicSound::KeyClick));
                let was_playing = self.status == TransportStatus::Play && !self.paused;
                self.trigger_flip(was_playing);
            }
            DeckUiAction::TrackSearch(dir) => {
                self.audio.send(AudioCommand::PlayMechanic(MechanicSound::KeyClick));
                self.start_track_search(dir);
            }
            DeckUiAction::ResetCounter => {
                self.audio.send(AudioCommand::PlayMechanic(MechanicSound::KeyClick));
                self.deck_ui
                    .reset_counter(self.library.current(), self.library.current_index);
            }
            DeckUiAction::ToggleMemoryStop => {
                self.audio.send(AudioCommand::PlayMechanic(MechanicSound::KeyClick));
                self.settings.memory_stop = !self.settings.memory_stop;
                self.save_settings();
            }
            DeckUiAction::CycleAutoReverse => {
                self.audio.send(AudioCommand::PlayMechanic(MechanicSound::KeyClick));
                self.settings.auto_reverse = self.settings.auto_reverse.next();
                self.save_settings();
            }
            DeckUiAction::ToggleSounds => {
                self.settings.mechanic_sounds = !self.settings.mechanic_sounds;
                self.audio
                    .send(AudioCommand::SetMechanicEnabled(self.settings.mechanic_sounds));
                self.save_settings();
            }
            DeckUiAction::ToggleLevelling => {
                self.audio.send(AudioCommand::PlayMechanic(MechanicSound::KeyClick));
                self.settings.levelling = !self.settings.levelling;
                self.save_settings();
                if let Some(c) = self.library.current() {
                    if let Some((_, Track::Audio(m), _)) = c.current_side_ref().current_track() {
                        let g = self.loudness.gain_or_queue(&m.file, self.settings.levelling);
                        self.audio.send(AudioCommand::SetLoudnessGain(g));
                    }
                }
            }
            DeckUiAction::ToggleCase => {
                self.audio.send(AudioCommand::PlayMechanic(MechanicSound::KeyClick));
                self.case_shown = !self.case_shown;
            }
            DeckUiAction::OpenSearch => {
                self.audio.send(AudioCommand::PlayMechanic(MechanicSound::KeyClick));
                self.search_modal.open_for_cassette(self.library.current_index);
            }
            DeckUiAction::ToggleRecord => {
                if !self.recorder.is_recording()
                    && self.library.current().is_some_and(|c| c.write_protected)
                {
                    self.audio.send(AudioCommand::PlayMechanic(MechanicSound::Reject));
                    self.show_banner(tr(
                        self.lang,
                        "Cassette is write-protected (disable read-only tab in Edit content)",
                    ));
                } else {
                    self.audio.send(AudioCommand::PlayMechanic(MechanicSound::KeyClick));
                    self.toggle_recording();
                }
            }
            DeckUiAction::RecordBlocked => {
                self.audio.send(AudioCommand::PlayMechanic(MechanicSound::Reject));
            }
            DeckUiAction::CycleRecordSource => {
                self.audio.send(AudioCommand::PlayMechanic(MechanicSound::KeyClick));
                self.settings.record_source = self.settings.record_source.next();
                self.save_settings();
            }
            DeckUiAction::ToggleTapeSound => {
                self.audio.send(AudioCommand::PlayMechanic(MechanicSound::KeyClick));
                self.settings.tape_sound = !self.settings.tape_sound;
                self.audio.send(AudioCommand::SetTapeSound {
                    enabled: self.settings.tape_sound,
                    tape_type: self.settings.tape_type,
                    dolby_nr: self.settings.dolby_nr,
                });
                self.save_settings();
            }
            DeckUiAction::CycleTapeType => {
                self.audio.send(AudioCommand::PlayMechanic(MechanicSound::KeyClick));
                self.settings.tape_type = self.settings.tape_type.next();
                self.audio.send(AudioCommand::SetTapeSound {
                    enabled: self.settings.tape_sound,
                    tape_type: self.settings.tape_type,
                    dolby_nr: self.settings.dolby_nr,
                });
                self.save_settings();
            }
            DeckUiAction::ToggleDolbyNr => {
                self.audio.send(AudioCommand::PlayMechanic(MechanicSound::KeyClick));
                self.settings.dolby_nr = !self.settings.dolby_nr;
                self.audio.send(AudioCommand::SetTapeSound {
                    enabled: self.settings.tape_sound,
                    tape_type: self.settings.tape_type,
                    dolby_nr: self.settings.dolby_nr,
                });
                self.save_settings();
            }
            DeckUiAction::SetVolume(vol) => {
                self.settings.set_master_volume(vol);
                self.audio.send(AudioCommand::SetMasterGain(self.settings.master_volume));
                self.save_settings();
            }
        }
    }

    fn process_audio_and_winding(&mut self, dt: f32) -> bool {
        let mut needs_repaint = false;

        // 1. Drain events from audio decoder
        for ev in self.audio.drain_events() {
            match ev {
                AudioEvent::Progress { side_frame } => {
                    if let Some(c) = self.library.current_mut() {
                        c.set_current_frame(side_frame);
                        needs_repaint = true;
                    }
                }
                AudioEvent::TrackFinished => {
                    if self.status == TransportStatus::Play {
                        if let Some(c) = self.library.current_mut() {
                            let side = c.current_side_mut();
                            let next_idx = side.current_track().map(|(i, _, _)| i + 1).unwrap_or(side.tracks.len());
                            if next_idx < side.tracks.len() {
                                let start = side.track_start_frame(next_idx);
                                side.set_current_frame(start);
                                self.play_from_current_frame();
                            } else {
                                let total = side.total_frame_count();
                                side.set_current_frame(total);
                                self.handle_side_end();
                            }
                        }
                        needs_repaint = true;
                    }
                }
                AudioEvent::Error(err) => {
                    self.show_banner(err);
                }
            }
        }

        // 2. Drain OS media keys
        for mk in self.media_keys.drain_actions() {
            match mk {
                MediaKeyAction::Play => self.start_playback(),
                MediaKeyAction::Pause => {
                    if self.status == TransportStatus::Play && !self.paused {
                        self.handle_deck_action(DeckUiAction::Pause);
                    }
                }
                MediaKeyAction::Toggle => {
                    if self.status == TransportStatus::Play {
                        self.handle_deck_action(DeckUiAction::Pause);
                    } else {
                        self.start_playback();
                    }
                }
                MediaKeyAction::Stop => self.stop_transport(false),
                MediaKeyAction::Next => self.start_track_search(1),
                MediaKeyAction::Previous => self.start_track_search(-1),
            }
            needs_repaint = true;
        }

        // 3. Recording watchdog & live tape head advancement while recording
        if self.recorder.is_recording() {
            if let (Some(start_secs), Some(c)) = (self.rec_start_seconds, self.library.current_mut()) {
                let live_secs = start_secs + self.recorder.elapsed_seconds();
                let target_frame = c.current_side_ref().frame_at_seconds(live_secs);
                c.set_current_frame(target_frame);
            }
            if self.recorder.check_max_duration_exceeded() {
                self.finish_recording();
            }
            needs_repaint = true;
        }

        // 4. Advance winding (RWND / FFWD) & Memory Stop & Track Search (respecting PAUSE)
        if !self.paused && matches!(self.status, TransportStatus::Rwnd | TransportStatus::Ffwd) {
            let frames_per_sec = 900.0; // crisp ~23x tape speed
            let delta = (frames_per_sec * dt).round().max(1.0) as u32;
            let mem_stop = self.settings.memory_stop;
            let target_search = self.search_target_frame;
            let counter_zero_raw = self.deck_ui.counter_zero;

            if let Some(c) = self.library.current_mut() {
                let prev = c.current_frame();
                let total = c.total_frame_count();
                let prev_cnt = DeckPanelState::counter_reading(
                    c.current_side_ref().position_seconds(),
                    c.current_side_ref().duration_seconds(),
                ) - counter_zero_raw;

                if self.status == TransportStatus::Ffwd {
                    let next = (prev + delta).min(total);
                    if let Some(t) = target_search {
                        if next >= t {
                            c.set_current_frame(t);
                            self.search_target_frame = None;
                            self.start_playback();
                            return true;
                        }
                    }
                    c.set_current_frame(next);
                    if next >= total {
                        self.auto_stop();
                    }
                } else {
                    let next = prev.saturating_sub(delta);
                    if let Some(t) = target_search {
                        if next <= t {
                            c.set_current_frame(t);
                            self.search_target_frame = None;
                            self.start_playback();
                            return true;
                        }
                    }
                    c.set_current_frame(next);
                    let next_cnt = DeckPanelState::counter_reading(
                        c.current_side_ref().position_seconds(),
                        c.current_side_ref().duration_seconds(),
                    ) - counter_zero_raw;
                    if mem_stop && target_search.is_none() && prev_cnt > 0.0 && next_cnt <= 0.0 {
                        self.auto_stop();
                    } else if next == 0 {
                        self.auto_stop();
                    }
                }
            }
            needs_repaint = true;
        }

        // 5. Advance 3D spool rotation (frozen when paused).
        // Viewed from the front (+Z), tape feeds off the left reel's outer-left side, runs left->right
        // across the bottom rollers, and winds onto the right reel's outer-right side: CCW (+angle) winds forward.
        let speed = if self.recorder.is_recording() || (self.status == TransportStatus::Play && !self.paused) {
            1.45 // rad/sec (CCW on screen)
        } else if !self.paused && self.status == TransportStatus::Ffwd {
            7.5
        } else if !self.paused && self.status == TransportStatus::Rwnd {
            -7.5
        } else {
            0.0
        };
        if speed != 0.0 {
            self.rotation = (self.rotation + speed * dt) % TAU;
            needs_repaint = true;
        }

        // 6. Advance 3D 180-degree flip animation
        if let Some(ref flip) = self.flip_anim {
            if flip.started_at.elapsed().as_secs_f32() >= FLIP_DURATION_SECS {
                let resume = flip.resume_play;
                self.flip_anim = None;
                if resume {
                    self.start_playback();
                }
            }
            needs_repaint = true;
        }

        // 6b. Smoothly glide player 3D orbit camera back to resting orientation after click
        if self.player_orbit_returning {
            let follow = 1.0 - (-dt / 0.10).exp();
            self.player_orbit_yaw += (0.0 - self.player_orbit_yaw) * follow;
            self.player_orbit_pitch += (0.0 - self.player_orbit_pitch) * follow;
            if self.player_orbit_yaw.abs() < 0.0015 && self.player_orbit_pitch.abs() < 0.0015 {
                self.player_orbit_yaw = 0.0;
                self.player_orbit_pitch = 0.0;
                self.player_orbit_returning = false;
            } else {
                needs_repaint = true;
            }
        }

        // 7. Tick VU meters (show live recording input levels while recording, playback levels otherwise)
        let active_meter = if self.recorder.is_recording() {
            self.recorder.meter()
        } else {
            self.audio.meter()
        };
        if self.deck_ui.tick_meters(active_meter) {
            needs_repaint = true;
        }

        needs_repaint
    }

    fn handle_keyboard_shortcuts(&mut self, ctx: &Context) {
        if self.search_modal.open {
            return;
        }
        // Ctrl+F works even while editing text: focuses the live shelf filter in Library, or opens modal in Player
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(Key::F)) {
            if matches!(self.view, ActiveView::Library) {
                self.focus_shelf_filter = true;
            } else {
                let scope = match &self.view {
                    ActiveView::Player => self.library.current_index,
                    ActiveView::DesignEditor(ed) => Some(ed.cassette_index),
                    ActiveView::ContentEditor { cassette_index } => Some(*cassette_index),
                    ActiveView::Library => None,
                };
                self.search_modal.open_for_cassette(scope);
            }
            return;
        }
        if matches!(self.view, ActiveView::Library)
            && !self.shelf_filter.is_empty()
            && ctx.input(|i| i.key_pressed(Key::Escape))
        {
            self.shelf_filter.clear();
            return;
        }
        if ctx.wants_keyboard_input() {
            return;
        }
        if !matches!(self.view, ActiveView::Player | ActiveView::Library) {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.view = if self.status == TransportStatus::Menu {
                    ActiveView::Library
                } else {
                    ActiveView::Player
                };
            }
            return;
        }

        if ctx.input(|i| i.key_pressed(Key::Space)) {
            if self.status == TransportStatus::Play && !self.paused {
                self.stop_transport(true);
            } else {
                self.handle_deck_action(DeckUiAction::Play);
            }
        } else if ctx.input(|i| i.key_pressed(Key::ArrowLeft)) {
            self.handle_deck_action(DeckUiAction::Rewind);
        } else if ctx.input(|i| i.key_pressed(Key::ArrowRight)) {
            self.handle_deck_action(DeckUiAction::Ffwd);
        } else if ctx.input(|i| i.key_pressed(Key::PageUp)) {
            self.handle_deck_action(DeckUiAction::TrackSearch(-1));
        } else if ctx.input(|i| i.key_pressed(Key::PageDown)) {
            self.handle_deck_action(DeckUiAction::TrackSearch(1));
        } else if ctx.input(|i| i.key_pressed(Key::I) || i.key_pressed(Key::Insert)) {
            self.handle_deck_action(DeckUiAction::ToggleCase);
        } else if ctx.input(|i| i.key_pressed(Key::R)) {
            self.handle_deck_action(DeckUiAction::ToggleRecord);
        } else if ctx.input(|i| i.key_pressed(Key::Num0)) {
            self.handle_deck_action(DeckUiAction::ResetCounter);
        } else if ctx.input(|i| i.key_pressed(Key::Escape) || i.key_pressed(Key::Backspace)) {
            if self.case_shown {
                self.case_shown = false;
            } else if self.status == TransportStatus::Play || self.status == TransportStatus::Ffwd || self.status == TransportStatus::Rwnd {
                self.stop_transport(true);
            } else {
                self.handle_deck_action(DeckUiAction::Eject);
            }
        }
    }
}

impl eframe::App for CassetteRetroApp {
    fn on_exit(&mut self) {
        self.stop_transport(false);
        self.save_settings();
        self.save_library();
    }

    fn update(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame_time).as_secs_f32().clamp(0.0, 0.1);
        self.last_frame_time = now;

        let animating = self.process_audio_and_winding(dt);
        self.handle_keyboard_shortcuts(ctx);

        // Native OS drag & drop handling
        let dragging_files = ctx.input(|i| !i.raw.hovered_files.is_empty());
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if !dropped.is_empty() {
            let editor_side = match self.view {
                ActiveView::ContentEditor { cassette_index } => Some((
                    cassette_index,
                    self.content_editor_pointer_side.unwrap_or(Side::A),
                )),
                _ => None,
            };
            self.handle_dropped_paths(dropped, editor_side);
        }

        // Export 3D OBJ confirmation dialog ("Open file / Open folder / Close")
        if let Some(exported_path) = self.obj_export_dialog.clone() {
            let mut close_dialog = false;
            egui::Window::new(tr(self.lang, "Export 3D OBJ...").trim_end_matches("..."))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label("Exported 3D OBJ (with MTL & label textures) to:");
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(exported_path.display().to_string())
                            .monospace()
                            .color(Color32::from_rgb(255, 206, 100)),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button(tr(self.lang, "Open file")).clicked() {
                            open_path_default(&exported_path);
                            close_dialog = true;
                        }
                        if ui.button(tr(self.lang, "Open folder")).clicked() {
                            open_file_in_os_explorer(&exported_path);
                            close_dialog = true;
                        }
                        if ui.button(tr(self.lang, "Close")).clicked() {
                            close_dialog = true;
                        }
                    });
                });
            if close_dialog {
                self.obj_export_dialog = None;
            }
        }

        // Track search modal (FIND / Ctrl+F; scoped to current cassette when a cassette is open)
        if let Some(hit) = show_search_modal(ctx, &mut self.search_modal, &self.library.cassettes, self.lang) {
            self.stop_transport(false);
            let switched_cassette = self.library.current_index != Some(hit.cassette_index);
            self.library.current_index = Some(hit.cassette_index);
            if let Some(c) = self.library.current_mut() {
                c.current_side = hit.side;
                let frame_pos = c.side(hit.side).track_start_frame(hit.track_index);
                c.set_current_frame(frame_pos);
            }
            self.view = ActiveView::Player;
            if switched_cassette {
                self.case_shown = false;
            }
            self.start_playback();
        }

        // Optional toast/status banner at top
        if let Some((msg, until)) = self.status_banner.clone() {
            if Instant::now() < until {
                egui::TopBottomPanel::top("status_banner").show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(msg).color(Color32::from_rgb(255, 200, 90)));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("X").clicked() {
                                self.status_banner = None;
                            }
                        });
                    });
                });
            } else {
                self.status_banner = None;
            }
        }

        // Bottom DeckPanel visible in Player view
        if matches!(self.view, ActiveView::Player) {
            egui::TopBottomPanel::bottom("deck_front_panel")
                .frame(
                    egui::Frame::new()
                        .fill(Color32::from_rgb(20, 21, 25))
                        .inner_margin(egui::Margin::symmetric(8, 6)),
                )
                .show(ctx, |ui| {
                    let actions = show_deck_panel(
                        ui,
                        &mut self.deck_ui,
                        self.library.current(),
                        self.status,
                        self.paused,
                        self.recorder.is_recording(),
                        self.case_shown,
                        &self.settings,
                        self.loudness.pending_count(),
                        self.lang,
                    );
                    for a in actions {
                        self.handle_deck_action(a);
                    }
                });
        }

        // Central main viewport
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::from_rgb(28, 30, 36)).inner_margin(10.0))
            .show(ctx, |ui| {
                let Some(render_state) = frame.wgpu_render_state() else {
                    ui.centered_and_justified(|ui| {
                        ui.label("wgpu render state unavailable.");
                    });
                    return;
                };

                match &mut self.view {
                    ActiveView::Library => {
                        if let Some(gpu) = self.gpu.as_mut() {
                            let acts = show_library_view(
                                ui,
                                render_state,
                                gpu,
                                &self.library,
                                self.settings.library_columns,
                                self.missing_count,
                                self.loudness.progress(),
                                &mut self.shelf_filter,
                                &mut self.focus_shelf_filter,
                                &mut self.library_list_shown,
                                &mut self.shelf_selected,
                                &mut self.shelf_drag,
                                self.lang,
                            );
                            for act in acts {
                                match act {
                                    LibraryUiAction::SelectCassette(idx) => {
                                        self.shelf_drag.clear();
                                        self.load_cassette(idx);
                                    }
                                    LibraryUiAction::EditDesign(idx) => {
                                        if let Some(c) = self.library.cassettes.get(idx) {
                                            self.shelf_drag.clear();
                                            self.view = ActiveView::DesignEditor(DesignEditorState::new(idx, c.current_side));
                                        }
                                    }
                                    LibraryUiAction::EditContent(idx) => {
                                        self.shelf_drag.clear();
                                        self.view = ActiveView::ContentEditor { cassette_index: idx };
                                    }
                                    LibraryUiAction::DeleteCassette(idx) => {
                                        self.shelf_drag.clear_drag();
                                        self.library.remove(idx);
                                        if let Some(g) = self.gpu.as_mut() {
                                            g.invalidate_all(render_state);
                                        }
                                        self.missing_count = list_missing_files(&self.library.cassettes).len();
                                        self.save_library();
                                    }
                                    LibraryUiAction::MoveShelfItem {
                                        item,
                                        target_row,
                                        target_col,
                                    } => {
                                        let cols = self.settings.library_columns;
                                        if let Some(perm) = self.library.move_shelf_item(
                                            item, target_row, target_col, cols,
                                        ) {
                                            if let Some(g) = self.gpu.as_mut() {
                                                g.apply_permutation(&perm);
                                            }
                                            self.shelf_drag.apply_permutation(&perm);
                                            self.save_library();
                                        }
                                    }
                                    LibraryUiAction::CreateFolder {
                                        target_cassette,
                                        dragged_cassette,
                                    } => {
                                        let cols = self.settings.library_columns;
                                        let default_name = tr(self.lang, "New Folder");
                                        if let Some((folder_id, perm)) = self
                                            .library
                                            .create_folder_from_cassettes(
                                                target_cassette,
                                                dragged_cassette,
                                                default_name,
                                                cols,
                                            )
                                        {
                                            if let Some(g) = self.gpu.as_mut() {
                                                g.apply_permutation(&perm);
                                            }
                                            self.shelf_drag.apply_permutation(&perm);
                                            if let Some((_, folder)) =
                                                self.library.folder_by_id(&folder_id)
                                            {
                                                self.shelf_drag.open_folder(folder, true);
                                            }
                                            self.save_library();
                                        }
                                    }
                                    LibraryUiAction::AddToFolder {
                                        cassette,
                                        folder_id,
                                    } => {
                                        let cols = self.settings.library_columns;
                                        if let Some(perm) = self.library.add_cassette_to_folder(
                                            cassette, &folder_id, cols,
                                        ) {
                                            if let Some(g) = self.gpu.as_mut() {
                                                g.apply_permutation(&perm);
                                            }
                                            self.shelf_drag.apply_permutation(&perm);
                                            self.save_library();
                                        }
                                    }
                                    LibraryUiAction::ExtractToShelf {
                                        cassette,
                                        target_row,
                                        target_col,
                                    } => {
                                        let cols = self.settings.library_columns;
                                        if let Some(perm) = self.library.extract_cassette_to_shelf(
                                            cassette, target_row, target_col, cols,
                                        ) {
                                            if let Some(g) = self.gpu.as_mut() {
                                                g.apply_permutation(&perm);
                                            }
                                            self.shelf_drag.apply_permutation(&perm);
                                            self.save_library();
                                        }
                                    }
                                    LibraryUiAction::RemoveFromFolder(cassette) => {
                                        let cols = self.settings.library_columns;
                                        if let Some(perm) =
                                            self.library.remove_cassette_from_folder(cassette, cols)
                                        {
                                            if let Some(g) = self.gpu.as_mut() {
                                                g.apply_permutation(&perm);
                                            }
                                            self.shelf_drag.apply_permutation(&perm);
                                            self.save_library();
                                        }
                                    }
                                    LibraryUiAction::ReorderInFolder {
                                        folder_id,
                                        cassette,
                                        target_slot,
                                    } => {
                                        let cols = self.settings.library_columns;
                                        if let Some(perm) = self.library.reorder_in_folder(
                                            &folder_id,
                                            cassette,
                                            target_slot,
                                            cols,
                                        ) {
                                            if let Some(g) = self.gpu.as_mut() {
                                                g.apply_permutation(&perm);
                                            }
                                            self.shelf_drag.apply_permutation(&perm);
                                            self.save_library();
                                        }
                                    }
                                    LibraryUiAction::RenameFolder {
                                        folder_id,
                                        new_name,
                                    } => {
                                        if self.library.rename_folder(&folder_id, &new_name) {
                                            self.save_library();
                                        }
                                    }
                                    LibraryUiAction::SortFolder(folder_id) => {
                                        let cols = self.settings.library_columns;
                                        if let Some(perm) =
                                            self.library.sort_folder_alphabetically(&folder_id, cols)
                                        {
                                            if let Some(g) = self.gpu.as_mut() {
                                                g.apply_permutation(&perm);
                                            }
                                            self.shelf_drag.apply_permutation(&perm);
                                            self.save_library();
                                        }
                                    }
                                    LibraryUiAction::UngroupFolder(folder_id) => {
                                        let cols = self.settings.library_columns;
                                        if let Some(perm) =
                                            self.library.ungroup_folder(&folder_id, cols)
                                        {
                                            if let Some(g) = self.gpu.as_mut() {
                                                g.apply_permutation(&perm);
                                            }
                                            self.shelf_drag.clear();
                                            self.save_library();
                                        }
                                    }
                                    LibraryUiAction::OpenAddFilesDialog => {
                                        if let Some(files) = rfd::FileDialog::new()
                                            .add_filter(
                                                "Audio & Playlists",
                                                &["mp3", "flac", "ogg", "opus", "m4a", "aac", "wav", "m3u", "m3u8"],
                                            )
                                            .pick_files()
                                        {
                                            self.handle_dropped_paths(files, None);
                                        }
                                    }
                                    LibraryUiAction::OpenAddFolderDialog => {
                                        if let Some(folders) = rfd::FileDialog::new().pick_folders() {
                                            self.handle_dropped_paths(folders, None);
                                        }
                                    }
                                    LibraryUiAction::CreateBlankCassette(mins) => {
                                        let design = self.next_distinct_design();
                                        let blank = Cassette::create_blank(mins, design);
                                        self.library.add_to_shelf(blank, self.settings.library_columns);
                                        self.save_library();
                                        self.show_banner(format!("Created blank C-{mins} cassette"));
                                    }
                                    LibraryUiAction::SortAlphabetically => {
                                        let cols = self.settings.library_columns;
                                        let perm = self.library.sort_alphabetically_with_columns(cols);
                                        if let Some(g) = self.gpu.as_mut() {
                                            g.apply_permutation(&perm);
                                        }
                                        self.shelf_drag.clear();
                                        self.save_library();
                                    }
                                    LibraryUiAction::FindMissingFiles => self.run_missing_files_relocator(),
                                    LibraryUiAction::ChangeColumns(delta) => {
                                        let next = (self.settings.library_columns as i32 + delta)
                                            .clamp(DeckSettings::MIN_COLUMNS as i32, DeckSettings::MAX_COLUMNS as i32)
                                            as usize;
                                        if next != self.settings.library_columns {
                                            self.settings.set_columns(next);
                                            self.shelf_drag.clear_drag();
                                            if let Some(perm) = self.library.normalize_shelf_for_columns(next) {
                                                if let Some(g) = self.gpu.as_mut() {
                                                    g.apply_permutation(&perm);
                                                }
                                                self.save_library();
                                            }
                                            self.save_settings();
                                        }
                                    }
                                }
                            }
                        }
                    }

                    ActiveView::Player => {
                        let Some(c_idx) = self.library.current_index else {
                            self.view = ActiveView::Library;
                            return;
                        };
                        // Mouse wheel over the deck bay adjusts volume smoothly
                        if !self.case_shown {
                            let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
                            if ui.rect_contains_pointer(ui.max_rect()) && scroll_y.abs() > 1.0 {
                                let step = if scroll_y > 0.0 { 3i32 } else { -3i32 };
                                let v = (self.settings.master_volume as i32 + step).clamp(0, 100) as u8;
                                self.handle_deck_action(DeckUiAction::SetVolume(v));
                            }
                        }

                        let Some(cassette) = self.library.cassettes.get(c_idx) else {
                            self.view = ActiveView::Library;
                            return;
                        };

                        let avail = ui.available_size();
                        let mut case_action: Option<CaseOverlayAction> = None;

                        // When the tracklist (J-card) is open, split horizontally so the spinning 3D cassette stays visible on the left!
                        let (well_w, card_w) = if self.case_shown {
                            let cw = (avail.x * 0.43).clamp(280.0, 480.0);
                            let ww = (avail.x - cw - 10.0).max(200.0);
                            (ww, cw)
                        } else {
                            (avail.x, 0.0)
                        };

                        ui.horizontal_top(|ui| {
                            let (rect, resp) = ui.allocate_exact_size(Vec2::new(well_w, avail.y), Sense::click_and_drag());

                            // Interactive subtle 3D orbit while holding & dragging; springs smoothly back on release
                            if resp.dragged_by(egui::PointerButton::Primary) {
                                let delta = resp.drag_delta();
                                self.player_orbit_returning = false;
                                self.player_orbit_yaw =
                                    (self.player_orbit_yaw + delta.x * 0.0065).clamp(-0.62, 0.62);
                                self.player_orbit_pitch =
                                    (self.player_orbit_pitch + delta.y * 0.0035).clamp(-0.22, 0.22);
                                ctx.request_repaint();
                            } else if !self.player_orbit_returning
                                && (self.player_orbit_yaw.abs() > 0.001 || self.player_orbit_pitch.abs() > 0.001)
                            {
                                self.player_orbit_returning = true;
                                ctx.request_repaint();
                            }

                            // Backlit tape deck well background
                            ui.painter().rect_filled(
                                rect,
                                egui::CornerRadius::same(10),
                                Color32::from_rgb(18, 20, 24),
                            );
                            ui.painter().rect_stroke(
                                rect,
                                egui::CornerRadius::same(10),
                                egui::Stroke::new(2.0_f32, Color32::from_rgb(54, 58, 66)),
                                egui::StrokeKind::Inside,
                            );

                            // Compute yaw (resting or 180° cubic ease-in-out flip) + live orbit offset
                            let base_yaw = if let Some(ref flip) = self.flip_anim {
                                let t = (flip.started_at.elapsed().as_secs_f32() / FLIP_DURATION_SECS).clamp(0.0, 1.0);
                                let ease = if t < 0.5 {
                                    4.0 * t * t * t
                                } else {
                                    1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
                                };
                                let start_yaw = if flip.outgoing_side == Side::A { 0.0 } else { PI };
                                start_yaw + ease * PI
                            } else if cassette.current_side == Side::A {
                                0.0
                            } else {
                                PI
                            };
                            let yaw = base_yaw + self.player_orbit_yaw;
                            let pitch = self.player_orbit_pitch;

                            let spool_angle = if cassette.current_side == Side::A {
                                self.rotation
                            } else {
                                -self.rotation
                            };

                            let dpr = ctx.pixels_per_point();
                            let inner_rect = rect.shrink(10.0);
                            let w = (inner_rect.width().max(64.0) * dpr).round() as u32;
                            let h = (inner_rect.height().max(48.0) * dpr).round() as u32;

                            if let Some(gpu) = self.gpu.as_mut() {
                                let tex_id = gpu.render_player_view(
                                    render_state,
                                    c_idx,
                                    cassette,
                                    w,
                                    h,
                                    yaw,
                                    pitch,
                                    spool_angle,
                                );
                                // Contact shadow cleanly clipped inside deck well
                                let well_painter = ui.painter().with_clip_rect(rect.shrink(3.0));
                                well_painter.image(
                                    tex_id,
                                    inner_rect.translate(Vec2::new(6.0, 8.0)),
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                    Color32::from_rgba_unmultiplied(0, 0, 0, 95),
                                );
                                well_painter.image(
                                    tex_id,
                                    inner_rect,
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            }

                            resp.context_menu(|ui| {
                                if ui.button(tr(self.lang, "Edit case design...")).clicked() {
                                    self.view = ActiveView::DesignEditor(DesignEditorState::new(c_idx, cassette.current_side));
                                    ui.close_menu();
                                }
                                if ui.button(tr(self.lang, "Edit content...")).clicked() {
                                    self.view = ActiveView::ContentEditor { cassette_index: c_idx };
                                    ui.close_menu();
                                }
                                if ui.button(tr(self.lang, "Show track list (I)")).clicked() {
                                    self.case_shown = !self.case_shown;
                                    ui.close_menu();
                                }
                            });

                            if self.case_shown {
                                ui.add_space(6.0);
                                ui.allocate_ui_with_layout(
                                    Vec2::new(card_w, avail.y),
                                    egui::Layout::top_down(egui::Align::Min),
                                    |ui| {
                                        case_action = show_case_overlay(ui, cassette);
                                    },
                                );
                            }
                        });

                        if let Some(act) = case_action {
                            match act {
                                CaseOverlayAction::Close => self.case_shown = false,
                                CaseOverlayAction::JumpToTrack { side, track_index } => {
                                    if let Some(c) = self.library.cassettes.get_mut(c_idx) {
                                        c.current_side = side;
                                        let frame_pos = c.side(side).track_start_frame(track_index);
                                        c.set_current_frame(frame_pos);
                                    }
                                    self.start_playback();
                                }
                            }
                        }
                    }

                    ActiveView::DesignEditor(editor_state) => {
                        let c_idx = editor_state.cassette_index;
                        let mut return_now = false;
                        let mut export_now = false;
                        let mut save_now = false;

                        if let (Some(gpu), Some(cassette)) =
                            (self.gpu.as_mut(), self.library.cassettes.get_mut(c_idx))
                        {
                            for act in show_design_editor(ui, render_state, gpu, editor_state, cassette, self.lang) {
                                match act {
                                    DesignEditorAction::Changed => save_now = true,
                                    DesignEditorAction::ExportObj => export_now = true,
                                    DesignEditorAction::Return => return_now = true,
                                }
                            }
                        }

                        if save_now {
                            self.save_library();
                        }
                        if export_now {
                            self.export_current_editor_obj(c_idx);
                        }
                        if return_now {
                            self.view = if self.status == TransportStatus::Menu {
                                ActiveView::Library
                            } else {
                                ActiveView::Player
                            };
                        }
                    }

                    ActiveView::ContentEditor { cassette_index } => {
                        let c_idx = *cassette_index;
                        let mut return_now = false;
                        let mut add_side = None;
                        let mut save_now = false;

                        if let Some(cassette) = self.library.cassettes.get_mut(c_idx) {
                            let res = show_content_editor(ui, cassette, self.lang, dragging_files);
                            self.content_editor_pointer_side = res.pointer_side;
                            for act in res.actions {
                                match act {
                                    ContentEditorAction::Changed => {
                                        if let Some(gpu) = self.gpu.as_mut() {
                                            gpu.invalidate_cassette(c_idx);
                                        }
                                        save_now = true;
                                    }
                                    ContentEditorAction::AddFilesToSide(side) => add_side = Some(side),
                                    ContentEditorAction::OpenFileLocation(path) => {
                                        open_file_in_os_explorer(&path);
                                    }
                                    ContentEditorAction::Return => return_now = true,
                                }
                            }
                        }

                        if save_now {
                            self.missing_count = list_missing_files(&self.library.cassettes).len();
                            self.save_library();
                        }
                        if let Some(side) = add_side {
                            if let Some(files) = rfd::FileDialog::new()
                                .add_filter(
                                    "Audio & Playlists",
                                    &["mp3", "flac", "ogg", "opus", "m4a", "aac", "wav", "m3u", "m3u8"],
                                )
                                .pick_files()
                            {
                                self.handle_dropped_paths(files, Some((c_idx, side)));
                            }
                        }
                        if return_now {
                            self.view = if self.status == TransportStatus::Menu {
                                ActiveView::Library
                            } else {
                                ActiveView::Player
                            };
                        }
                    }
                }
            });

        // Smart repaint scheduling: 60 FPS only when active/animating, 4 FPS for background loudness progress, ~0% CPU when idle!
        if animating || self.recorder.is_recording() {
            ctx.request_repaint_after(Duration::from_millis(16));
        } else if self.loudness.pending_count() > 0 {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }
}

fn open_path_default(path: &std::path::Path) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", ""])
            .arg(path)
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(path).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
}

fn open_file_in_os_explorer(path: &std::path::Path) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("explorer.exe")
            .arg(format!("/select,{}", path.display()))
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open")
            .arg("-R")
            .arg(path)
            .spawn();
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(parent) = path.parent() {
            let _ = std::process::Command::new("xdg-open").arg(parent).spawn();
        }
    }
}

#[cfg(target_os = "windows")]
fn extract_hwnd(cc: &eframe::CreationContext<'_>) -> Option<*mut std::ffi::c_void> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = cc.window_handle().ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get() as *mut std::ffi::c_void),
        _ => None,
    }
}

#[cfg(not(target_os = "windows"))]
fn extract_hwnd(_cc: &eframe::CreationContext<'_>) -> Option<*mut std::ffi::c_void> {
    None
}
