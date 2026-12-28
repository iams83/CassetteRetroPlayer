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
            clip_start_seconds: 0.0,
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
        assert!(!blank.write_protected, "Blank cassettes must be writable by default");
        assert_eq!(blank.tape_length_minutes(), 90);
        assert!((blank.side_a.duration_seconds() - 2700.0).abs() < 1.0);
        assert!((blank.side_b.duration_seconds() - 2700.0).abs() < 1.0);
        lib.add(blank);

        let music = Cassette::from_balanced_tracks(
            vec![sample_track("LockedSong", 120.0)],
            CassetteDesignModel::default(),
        );
        assert!(music.write_protected, "Music cassettes must be read-only by default");
        lib.add(music);

        let mut store = LibraryStorage::new(path.clone());
        store.save(&lib).unwrap();

        let mut store2 = LibraryStorage::new(path);
        let report = store2.load(|_| None);
        assert!(!report.incomplete);
        assert_eq!(report.library.cassettes.len(), 2);
        let loaded = &report.library.cassettes[0];
        assert!(!loaded.write_protected);
        assert_eq!(loaded.tape_minutes, 90);
        assert_eq!(loaded.tape_length_minutes(), 90);
        assert!((loaded.side_a.duration_seconds() - 2700.0).abs() < 1.0);
        assert!(report.library.cassettes[1].write_protected);
    }

    #[test]
    fn overwrite_recording_splits_tracks_non_destructively_and_roundtrips_json() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(".cassettelibrary.json");

        // 1. Overwrite right in the middle of Track 1 (0..180s) with a 30s recording at 60..90s
        let mut c = Cassette::from_sides(
            vec![
                sample_track("SongOne", 180.0),
                sample_track("SongTwo", 120.0),
            ],
            vec![sample_track("SideBSong", 300.0)],
            CassetteDesignModel::default(),
        );
        c.overwrite_recording_at(Side::A, 60.0, sample_track("RecTake", 30.0));

        assert_eq!(c.side_a.audio_track_count(), 4);
        let a: Vec<&TrackMetadata> = c.side_a.audio_tracks().collect();
        assert_eq!(a[0].title, "SongOne");
        assert!((a[0].clip_start_seconds - 0.0).abs() < 0.05);
        assert!((a[0].track_length - 60.0).abs() < 0.1);

        assert_eq!(a[1].title, "RecTake");
        assert!((a[1].clip_start_seconds - 0.0).abs() < 0.05);
        assert!((a[1].track_length - 30.0).abs() < 0.1);

        assert_eq!(a[2].title, "SongOne");
        assert!((a[2].clip_start_seconds - 90.0).abs() < 0.1);
        assert!((a[2].track_length - 90.0).abs() < 0.1);

        assert_eq!(a[3].title, "SongTwo");
        assert!((c.side_a.position_seconds() - 90.0).abs() < 0.1);

        // 2. Overwrite spanning from middle of SongOne's tail across into middle of SongTwo (150..210s)
        c.overwrite_recording_at(Side::A, 150.0, sample_track("SecondTake", 60.0));
        let a2: Vec<&TrackMetadata> = c.side_a.audio_tracks().collect();
        // Expect: SongOne(0..60), RecTake(0..30), SongOne(90..150, len 60), SecondTake(0..60), SongTwo(clipStart 30, len 90)
        assert_eq!(a2.len(), 5);
        assert_eq!(a2[2].title, "SongOne");
        assert!((a2[2].clip_start_seconds - 90.0).abs() < 0.1);
        assert!((a2[2].track_length - 60.0).abs() < 0.1);
        assert_eq!(a2[3].title, "SecondTake");
        assert_eq!(a2[4].title, "SongTwo");
        assert!((a2[4].clip_start_seconds - 30.0).abs() < 0.1);
        assert!((a2[4].track_length - 90.0).abs() < 0.1);

        // 3. Mid-blank overwrite on a C90 blank cassette at 120s -> preserves leading blank + JSON roundtrips
        let mut blank = Cassette::create_blank(90, CassetteDesignModel::default());
        blank.overwrite_recording_at(Side::A, 120.0, sample_track("VoiceMemo", 30.0));
        assert!(blank.side_a.tracks[0].is_blank());
        assert!((blank.side_a.tracks[0].duration_seconds() - 120.0).abs() < 0.1);
        assert_eq!(blank.side_a.tracks[1].metadata().unwrap().title, "VoiceMemo");

        let mut lib = CassetteLibrary::default();
        lib.add(c);
        lib.add(blank);
        let mut store = LibraryStorage::new(path.clone());
        store.save(&lib).unwrap();

        let mut store2 = LibraryStorage::new(path);
        let loaded = store2.load(|_| None);
        assert!(!loaded.incomplete);
        let lc0_tracks: Vec<&TrackMetadata> = loaded.library.cassettes[0].side_a.audio_tracks().collect();
        assert_eq!(lc0_tracks.len(), 5);
        assert!((lc0_tracks[4].clip_start_seconds - 30.0).abs() < 0.1);
        let lc1 = &loaded.library.cassettes[1];
        assert!(lc1.side_a.tracks[0].is_blank());
        assert!((lc1.side_a.tracks[0].duration_seconds() - 120.0).abs() < 0.1);
        assert_eq!(lc1.side_a.tracks[1].metadata().unwrap().title, "VoiceMemo");
    }

    #[test]
    fn shelf_drag_cascade_above_below_and_json_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(".cassettelibrary.json");

        let make_cassette = |name: &str| {
            let mut c = Cassette::from_sides(vec![], vec![], CassetteDesignModel::default());
            c.side_a.header_line = name.to_string();
            c
        };

        let mut lib = CassetteLibrary::default();
        for name in ["A", "B", "C", "D", "E", "F"] {
            lib.add(make_cassette(name));
        }
        lib.current_index = Some(0); // A
        let cols = 4;

        // 1. Dense shelf: Row 0 = [A, B, C, D], Row 1 = [E, F, ., .]
        // Drag F (index 5, slot 1,1) onto A (slot 0,0) -> cascades A->B->C->D->E->(1,1)
        let perm = lib.move_cassette_to_shelf(5, 0, 0, cols).unwrap();
        assert_eq!(perm.len(), 6);
        let names: Vec<&str> = lib.cassettes.iter().map(|c| c.display_name()).collect();
        assert_eq!(names, vec!["F", "A", "B", "C", "D", "E"]);
        assert_eq!(lib.current_index, Some(1)); // A moved to index 1
        assert_eq!(lib.cassettes[0].shelf_pos, Some((0, 0)));
        assert_eq!(lib.cassettes[5].shelf_pos, Some((1, 1)));

        // 2. Drop below the current grid onto row 2, col 2 (respecting cols = 4)
        // Drag E (index 5, currently at (1,1)) to (2, 2)
        lib.move_cassette_to_shelf(5, 2, 2, cols).unwrap();
        assert_eq!(lib.cassettes[5].display_name(), "E");
        assert_eq!(lib.cassettes[5].shelf_pos, Some((2, 2)));

        // 3. Drop ABOVE the current grid (target_row = -1, col = 1)
        // Drag E (index 5) above row 0 into col 1 -> all others shift down by +1 row
        lib.move_cassette_to_shelf(5, -1, 1, cols).unwrap();
        assert_eq!(lib.cassettes[0].display_name(), "E");
        assert_eq!(lib.cassettes[0].shelf_pos, Some((0, 1)));
        assert_eq!(lib.cassettes[1].display_name(), "F");
        assert_eq!(lib.cassettes[1].shelf_pos, Some((1, 0)));
        assert_eq!(lib.cassettes[5].display_name(), "D");
        assert_eq!(lib.cassettes[5].shelf_pos, Some((2, 0)));

        // 4. Cascade into nearest free slot on a sparse shelf:
        // Row 0 = [., E, ., .], Row 1 = [F, A, B, C], Row 2 = [D, ., ., .]
        // Drop D (index 5, at (2,0)) onto A (1,1) -> backward free slot is (0,3) (dist 2),
        // forward free slot is (2,0) (dist 3) -> backward wins: F->(0,3), A->(1,0), D->(1,1)
        lib.move_cassette_to_shelf(5, 1, 1, cols).unwrap();
        let pos_of = |name: &str| {
            lib.cassettes
                .iter()
                .find(|c| c.display_name() == name)
                .unwrap()
                .shelf_pos
        };
        assert_eq!(pos_of("E"), Some((0, 1)));
        assert_eq!(pos_of("F"), Some((0, 3)));
        assert_eq!(pos_of("A"), Some((1, 0)));
        assert_eq!(pos_of("D"), Some((1, 1)));
        assert_eq!(pos_of("B"), Some((1, 2)));
        assert_eq!(pos_of("C"), Some((1, 3)));

        // 5. Persist & reload shelfRow/shelfCol via JSON
        let mut store = LibraryStorage::new(path.clone());
        store.save(&lib).unwrap();
        let mut store2 = LibraryStorage::new(path);
        let loaded = store2.load(|_| None);
        assert!(!loaded.incomplete);
        assert_eq!(loaded.library.cassettes[0].shelf_pos, Some((0, 1)));
        assert_eq!(loaded.library.cassettes[1].shelf_pos, Some((0, 3)));

        // 6. Shrinking columns from 4 -> 3 keeps all col < 3 with zero collisions
        lib.normalize_shelf_for_columns(3);
        let mut seen = std::collections::HashSet::new();
        for c in &lib.cassettes {
            let (r, col) = c.shelf_pos.unwrap();
            assert!(col < 3, "Column {col} must be < 3");
            assert!(seen.insert((r, col)), "Duplicate position ({r}, {col})");
        }

        // 7. Sort alphabetically resets custom positions to dense layout
        lib.sort_alphabetically();
        assert!(lib.cassettes.iter().all(|c| c.shelf_pos.is_none()));
        assert!(lib.is_sorted_alphabetically());
    }

    #[test]
    fn single_level_folders_merge_rename_extract_ungroup_and_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(".cassettelibrary.json");

        let make_cassette = |name: &str| {
            let mut c = Cassette::from_sides(vec![], vec![], CassetteDesignModel::default());
            c.side_a.header_line = name.to_string();
            c
        };

        let mut lib = CassetteLibrary::default();
        for name in ["Alpha", "Beta", "Gamma", "Delta"] {
            lib.add(make_cassette(name));
        }
        let cols = 4;

        // 1. Merge Delta (idx 3) onto Alpha (idx 0) -> creates folder at (0, 0) with [Alpha, Delta]
        let (fid, _) = lib
            .create_folder_from_cassettes(0, 3, "New Folder", cols)
            .unwrap();
        assert_eq!(lib.folders.len(), 1);
        assert_eq!(lib.folders[0].shelf_pos, Some((0, 0)));
        assert_eq!(lib.folder_cassettes(&fid).len(), 2);

        // 2. Rename folder
        assert!(lib.rename_folder(&fid, "Synth Classics"));
        assert_eq!(lib.folders[0].name, "Synth Classics");

        // 3. Add Gamma into folder
        let gamma_idx = lib
            .cassettes
            .iter()
            .position(|c| c.display_name() == "Gamma")
            .unwrap();
        lib.add_cassette_to_folder(gamma_idx, &fid, cols).unwrap();
        assert_eq!(lib.folder_cassettes(&fid).len(), 3);

        // 4. Move the folder itself onto row 1, col 2 (respects cols = 4)
        lib.move_shelf_item(ShelfItem::Folder(0), 1, 2, cols).unwrap();
        assert_eq!(lib.folders[0].shelf_pos, Some((1, 2)));

        // 5. JSON roundtrip preserves folders, folderId, and shelf positions
        let mut store = LibraryStorage::new(path.clone());
        store.save(&lib).unwrap();
        let mut store2 = LibraryStorage::new(path);
        let loaded = store2.load(|_| None);
        assert!(!loaded.incomplete);
        assert_eq!(loaded.library.folders.len(), 1);
        assert_eq!(loaded.library.folders[0].name, "Synth Classics");
        assert_eq!(loaded.library.folders[0].shelf_pos, Some((1, 2)));
        assert_eq!(loaded.library.folder_cassettes(&fid).len(), 3);

        // 6. Extract one cassette from folder directly onto row 0, col 3
        let delta_idx = lib
            .cassettes
            .iter()
            .position(|c| c.display_name() == "Delta")
            .unwrap();
        lib.extract_cassette_to_shelf(delta_idx, 0, 3, cols).unwrap();
        assert_eq!(lib.folder_cassettes(&fid).len(), 2);
        let delta = lib
            .cassettes
            .iter()
            .find(|c| c.display_name() == "Delta")
            .unwrap();
        assert!(delta.folder_id.is_none());
        assert_eq!(delta.shelf_pos, Some((0, 3)));

        // 7. Ungroup folder dissolves it cleanly and puts all cassettes back on the shelf
        lib.ungroup_folder(&fid, cols).unwrap();
        assert!(lib.folders.is_empty());
        assert!(lib.cassettes.iter().all(|c| c.folder_id.is_none()));
        assert_eq!(lib.cassettes.len(), 4);

        // 8. Auto-naming from common artist (track metadata & "Artist - Album" fallback) + SortFolder
        let mut dm1 = Cassette::from_sides(
            vec![{
                let mut t = sample_track("Enjoy the Silence", 250.0);
                t.artist = "Depeche Mode".to_string();
                t
            }],
            vec![],
            CassetteDesignModel::default(),
        );
        dm1.side_a.header_line = "Violator".to_string();
        let mut dm2 = Cassette::from_sides(
            vec![{
                let mut t = sample_track("Never Let Me Down Again", 280.0);
                t.artist = "depeche mode".to_string();
                t
            }],
            vec![],
            CassetteDesignModel::default(),
        );
        dm2.side_a.header_line = "Music for the Masses".to_string();
        let i1 = lib.add(dm1);
        let i2 = lib.add(dm2);
        let (dm_fid, _) = lib
            .create_folder_from_cassettes(i1, i2, "New Folder", cols)
            .unwrap();
        assert_eq!(
            lib.folder_by_id(&dm_fid).unwrap().1.name,
            "Depeche Mode",
            "Should inherit common artist name when creating folder"
        );
        assert!(!lib.folder_is_sorted(&dm_fid)); // Violator before Music for the Masses
        lib.sort_folder_alphabetically(&dm_fid, cols).unwrap();
        assert!(lib.folder_is_sorted(&dm_fid));
        let dm_members = lib.folder_cassettes(&dm_fid);
        assert_eq!(lib.cassettes[dm_members[0]].display_name(), "Music for the Masses");
        assert_eq!(lib.cassettes[dm_members[1]].display_name(), "Violator");

        // 9. Importing a folder-of-folders groups its album cassettes into a named ShelfFolder
        let sub_a = make_cassette("Album 1");
        let sub_b = make_cassette("Album 2");
        let imp_fid = lib
            .add_folder_with_cassettes("Pink Floyd".to_string(), vec![sub_a, sub_b], cols)
            .unwrap();
        assert_eq!(lib.folder_by_id(&imp_fid).unwrap().1.name, "Pink Floyd");
        assert_eq!(lib.folder_cassettes(&imp_fid).len(), 2);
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
