//! Domain models, persistence, search, playlist handling, relocator, and i18n for Cassette Retro Player.

pub mod i18n;
pub mod model;
pub mod playlist;
pub mod relocator;
pub mod search;
pub mod storage;

#[cfg(test)]
mod tests {
    use super::*;
    use model::*;
    use std::path::PathBuf;
    use storage::LibraryStorage;

    fn sample_track(name: &str, secs: f64) -> TrackMetadata {
        let frames = (secs / BLANK_FRAME_SECONDS).round() as u32;
        TrackMetadata {
            file: PathBuf::from(format!("C:\\Music\\{name}.mp3")),
            artist: "Björk".to_string(),
            album: "Debut".to_string(),
            year: "1993".to_string(),
            title: name.to_string(),
            bitrate: "320 Kbps".to_string(),
            channels: "Stereo".to_string(),
            track_length: secs,
            total_frame_count: frames,
        }
    }

    #[test]
    fn cassette_balances_sides_and_preserves_reverse_time() {
        let tracks = vec![
            sample_track("One", 180.0),
            sample_track("Two", 210.0),
            sample_track("Three", 120.0),
        ];
        let mut c = Cassette::from_balanced_tracks(tracks, CassetteDesignModel::default());
        assert!((c.side_a.duration_seconds() - c.side_b.duration_seconds()).abs() < 0.05);

        let total = c.side_a.duration_seconds();
        c.set_progress(0.25);
        let played = c.side_a.position_seconds();
        c.reverse();
        assert_eq!(c.current_side, Side::B);
        let pos_b = c.side_b.position_seconds();
        assert!(((total - played) - pos_b).abs() < 0.1);
    }

    #[test]
    fn json_library_roundtrip_and_java_compatibility() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(".cassettelibrary.json");

        let mut lib = CassetteLibrary::default();
        let c = Cassette::from_sides(
            vec![sample_track("Human Behaviour", 252.0)],
            vec![sample_track("Venus as a Boy", 282.0)],
            CassetteDesignModel::random_preset(0),
        );
        lib.add(c);

        let mut store = LibraryStorage::new(path.clone());
        let saved = store.save(&lib).unwrap();
        assert!(matches!(saved, storage::LibrarySaveOutcome::Saved(_)));

        let mut store2 = LibraryStorage::new(path);
        let loaded = store2.load(|_| None);
        assert!(!loaded.incomplete);
        assert_eq!(loaded.library.cassettes.len(), 1);
        assert_eq!(
            loaded.library.cassettes[0].design.design,
            CassetteDesign::Chrome90
        );
        assert_eq!(
            loaded.library.cassettes[0].side_a.audio_track_count(),
            1
        );
    }

    #[test]
    fn search_folds_accents_and_finds_tracks() {
        let c1 = Cassette::from_sides(
            vec![sample_track("Human Behaviour", 252.0)],
            vec![],
            CassetteDesignModel::default(),
        );
        let c2 = Cassette::from_sides(
            vec![sample_track("Human Nature", 240.0)],
            vec![],
            CassetteDesignModel::default(),
        );
        let all_hits = search::find_tracks(&[c1.clone(), c2], "bjork human", 10);
        assert_eq!(all_hits.len(), 2);

        let scoped_hits = search::find_tracks_in_cassette(&c1, 0, "human", 10);
        assert_eq!(scoped_hits.len(), 1);
        assert_eq!(scoped_hits[0].title, "Human Behaviour");
        assert_eq!(scoped_hits[0].cassette_index, 0);
    }

    #[test]
    fn next_distinct_covers_all_22_designs_without_repeats() {
        let total = CassetteDesign::ALL.len();
        assert_eq!(total, 22);
        let mut designs = Vec::new();
        for _ in 0..total {
            let refs: Vec<&CassetteDesignModel> = designs.iter().collect();
            designs.push(CassetteDesignModel::next_distinct(&refs));
        }
        let unique: std::collections::HashSet<CassetteDesign> =
            designs.iter().map(|d| d.design).collect();
        assert_eq!(unique.len(), total, "Expected all {total} designs before repeating");
    }

    #[test]
    fn randomize_different_changes_design_and_colors() {
        let mut current = CassetteDesignModel::default();
        for _ in 0..30 {
            let next = current.randomize_different();
            assert_ne!(next.design, current.design, "Randomize must choose a different design");
            assert!(
                next.case_color != current.case_color
                    || next.label_color(0) != current.label_color(0),
                "Randomize must choose new colors"
            );
            assert!(next.case_translucency.is_none());
            current = next;
        }
    }

    #[test]
    fn library_sort_alphabetically_preserves_current_and_detects_order() {
        let mut lib = CassetteLibrary::default();
        let mut c_z = Cassette::from_sides(vec![], vec![], CassetteDesignModel::default());
        c_z.side_a.header_line = "Zebra Mix".to_string();
        let mut c_a = Cassette::from_sides(vec![], vec![], CassetteDesignModel::default());
        c_a.side_a.header_line = "Ángel Rock".to_string();
        let mut c_m = Cassette::from_sides(vec![], vec![], CassetteDesignModel::default());
        c_m.side_a.header_line = "Midnight Tape".to_string();

        lib.add(c_z);
        lib.add(c_a);
        lib.add(c_m);
        lib.current_index = Some(2); // Midnight Tape

        assert!(!lib.is_sorted_alphabetically());
        lib.sort_alphabetically();
        assert!(lib.is_sorted_alphabetically());
        assert_eq!(lib.cassettes[0].display_name(), "Ángel Rock");
        assert_eq!(lib.cassettes[1].display_name(), "Midnight Tape");
        assert_eq!(lib.cassettes[2].display_name(), "Zebra Mix");
        assert_eq!(lib.current_index, Some(1));
    }

    #[test]
    fn blank_cassette_roundtrips_tape_minutes_and_balances_both_sides() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(".cassettelibrary.json");

        let mut lib = CassetteLibrary::default();
        let blank = Cassette::create_blank(90, CassetteDesignModel::default());
        assert_eq!(blank.tape_length_minutes(), 90);
        assert!((blank.side_a.duration_seconds() - 2700.0).abs() < 1.0);
        assert!((blank.side_b.duration_seconds() - 2700.0).abs() < 1.0);
        lib.add(blank);

        let mut store = LibraryStorage::new(path.clone());
        store.save(&lib).unwrap();

        let mut store2 = LibraryStorage::new(path);
        let report = store2.load(|_| None);
        assert!(!report.incomplete);
        assert_eq!(report.library.cassettes.len(), 1);
        let loaded = &report.library.cassettes[0];
        assert_eq!(loaded.tape_minutes, 90);
        assert_eq!(loaded.tape_length_minutes(), 90);
        assert!((loaded.side_a.duration_seconds() - 2700.0).abs() < 1.0);
    }

    #[test]
    fn real_user_library_parses_if_present() {
        let user_lib = LibraryStorage::default_path();
        if user_lib.is_file() {
            let mut store = LibraryStorage::new(user_lib);
            let report = store.load(|_| None);
            assert!(!report.incomplete, "Warnings: {:?}", report.warnings);
            assert!(
                !report.library.cassettes.is_empty(),
                "Expected cassettes in user library"
            );
        }
    }
}
