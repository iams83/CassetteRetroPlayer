use crp_core::i18n::{Language, tr};
use crp_core::model::Cassette;
use crp_core::search::{SearchHit, find_tracks, find_tracks_in_cassette};
use egui::{Color32, Context, Key, RichText, ScrollArea, Window};

#[derive(Default)]
pub struct SearchModalState {
    pub open: bool,
    pub query: String,
    pub selected: usize,
    pub focus_input: bool,
    /// When `Some(idx)`, searches strictly inside that cassette instead of the whole library.
    pub scope_cassette: Option<usize>,
}

impl SearchModalState {
    pub fn open_for_cassette(&mut self, cassette_index: Option<usize>) {
        if self.scope_cassette != cassette_index {
            self.query.clear();
        }
        self.scope_cassette = cassette_index;
        self.open = true;
        self.selected = 0;
        self.focus_input = true;
    }
}

/// Track search modal (`FIND` / `Ctrl+F`): scoped to the currently open cassette when
/// `state.scope_cassette` is `Some(idx)`, or global across all cassettes otherwise.
pub fn show_search_modal(
    ctx: &Context,
    state: &mut SearchModalState,
    cassettes: &[Cassette],
    lang: Language,
) -> Option<SearchHit> {
    if !state.open {
        return None;
    }

    let scoped = state
        .scope_cassette
        .and_then(|idx| cassettes.get(idx).map(|c| (idx, c)));

    let mut chosen: Option<SearchHit> = None;
    let hits = if let Some((idx, cassette)) = scoped {
        find_tracks_in_cassette(cassette, idx, &state.query, 80)
    } else {
        find_tracks(cassettes, &state.query, 80)
    };
    if !hits.is_empty() {
        state.selected = state.selected.min(hits.len() - 1);
    } else {
        state.selected = 0;
    }

    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        state.open = false;
        return None;
    }
    if ctx.input(|i| i.key_pressed(Key::ArrowDown)) && !hits.is_empty() {
        state.selected = (state.selected + 1).min(hits.len() - 1);
    }
    if ctx.input(|i| i.key_pressed(Key::ArrowUp)) && state.selected > 0 {
        state.selected -= 1;
    }
    if ctx.input(|i| i.key_pressed(Key::Enter)) {
        if let Some(hit) = hits.get(state.selected) {
            chosen = Some(hit.clone());
            state.open = false;
        }
    }

    let title = if let Some((_, cassette)) = scoped {
        format!("{} — {}", tr(lang, "Find a track"), cassette.display_name())
    } else {
        tr(lang, "Find a track").to_string()
    };
    let hint_text = if scoped.is_some() {
        tr(lang, "Artist or track title...")
    } else {
        tr(lang, "Artist, title, album, or cassette name...")
    };
    let empty_msg = if scoped.is_some() {
        tr(lang, "Type keywords to search in this cassette (accents ignored).")
    } else {
        tr(lang, "Type keywords to search across all cassettes (accents ignored).")
    };

    let mut is_open = state.open;
    Window::new(title)
        .open(&mut is_open)
        .collapsible(false)
        .resizable(true)
        .default_width(560.0)
        .default_height(380.0)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            let te = ui.add(
                egui::TextEdit::singleline(&mut state.query)
                    .hint_text(hint_text)
                    .desired_width(f32::INFINITY),
            );
            if state.focus_input {
                te.request_focus();
                state.focus_input = false;
            }
            if te.changed() {
                state.selected = 0;
            }
            ui.add_space(6.0);

            if state.query.trim().is_empty() {
                ui.label(RichText::new(empty_msg).color(Color32::from_rgb(150, 156, 168)));
            } else if hits.is_empty() {
                ui.label(
                    RichText::new(tr(lang, "No matching tracks found."))
                        .color(Color32::from_rgb(180, 140, 140)),
                );
            } else {
                ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                    for (idx, hit) in hits.iter().enumerate() {
                        let sel = idx == state.selected;
                        let label = if scoped.is_some() {
                            let secs = (hit.start_seconds + 1e-6).floor() as u64;
                            format!(
                                "{}   [SIDE {} · {:02}:{:02}]",
                                hit.track_text(),
                                hit.side.as_str(),
                                secs / 60,
                                secs % 60
                            )
                        } else {
                            format!("{}   [{}]", hit.track_text(), hit.place_text())
                        };
                        let resp = ui.selectable_label(sel, label);
                        if resp.clicked() {
                            chosen = Some(hit.clone());
                        }
                    }
                });
            }
        });

    if chosen.is_some() {
        state.open = false;
    } else {
        state.open = is_open;
    }
    chosen
}
