use super::cassette::Cassette;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TransportStatus {
    #[default]
    Menu,
    Stop,
    Rwnd,
    Play,
    Ffwd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AutoReverse {
    #[default]
    Off,
    Once,
    Loop,
}

impl AutoReverse {
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::Once,
            Self::Once => Self::Loop,
            Self::Loop => Self::Off,
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Off => "OFF",
            Self::Once => "ONCE",
            Self::Loop => "LOOP",
        }
    }
}

/// Analog cassette formulation modeled by the built-in DSP tape stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TapeType {
    /// Type I (Normal / Ferric): warm, earliest saturation, soft treble, most hiss.
    #[default]
    Normal,
    /// Type II (Chrome / CrO2): clearer, balanced saturation and extended treble.
    Chrome,
    /// Type IV (Metal): widest bandwidth, lowest distortion and hiss.
    Metal,
}

impl TapeType {
    pub fn next(self) -> Self {
        match self {
            Self::Normal => Self::Chrome,
            Self::Chrome => Self::Metal,
            Self::Metal => Self::Normal,
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Normal => "I",
            Self::Chrome => "II",
            Self::Metal => "IV",
        }
    }

    pub fn to_u8(self) -> u8 {
        match self {
            Self::Normal => 0,
            Self::Chrome => 1,
            Self::Metal => 2,
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Chrome,
            2 => Self::Metal,
            _ => Self::Normal,
        }
    }
}

/// Audio capture source for the deck `REC` key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RecordSource {
    /// System audio loopback (what the computer is playing).
    #[default]
    System,
    /// Default microphone / line input.
    Microphone,
    /// System audio and microphone mixed together into one take.
    SystemAndMic,
}

impl RecordSource {
    pub fn next(self) -> Self {
        match self {
            Self::System => Self::Microphone,
            Self::Microphone => Self::SystemAndMic,
            Self::SystemAndMic => Self::System,
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::System => "IN:SYS",
            Self::Microphone => "IN:MIC",
            Self::SystemAndMic => "IN:S+M",
        }
    }
}

/// Persisted user switches and preferences.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeckSettings {
    pub auto_reverse: AutoReverse,
    pub mechanic_sounds: bool,
    pub levelling: bool,
    pub memory_stop: bool,
    pub record_source: RecordSource,
    pub tape_sound: bool,
    pub tape_type: TapeType,
    pub dolby_nr: bool,
    pub library_columns: usize,
    pub master_volume: u8,
    pub mechanic_volume: u8,
    pub language: String,
}

impl Default for DeckSettings {
    fn default() -> Self {
        Self {
            auto_reverse: AutoReverse::Off,
            mechanic_sounds: true,
            levelling: true,
            memory_stop: false,
            record_source: RecordSource::System,
            tape_sound: false,
            tape_type: TapeType::Normal,
            dolby_nr: true,
            library_columns: 4,
            master_volume: 75,
            mechanic_volume: 22,
            language: "auto".to_string(),
        }
    }
}

impl DeckSettings {
    pub const MIN_COLUMNS: usize = 2;
    pub const MAX_COLUMNS: usize = 10;

    pub fn set_columns(&mut self, cols: usize) {
        self.library_columns = cols.clamp(Self::MIN_COLUMNS, Self::MAX_COLUMNS);
    }

    pub fn set_master_volume(&mut self, vol: u8) {
        self.master_volume = vol.min(100);
    }
}

/// A single-level iPhone-style folder on the gallery shelf grouping multiple cassettes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShelfFolder {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shelf_pos: Option<(usize, usize)>,
}

/// Top-level item displayed on the gallery shelf (either a loose cassette or a single-level folder).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShelfItem {
    Cassette(usize),
    Folder(usize),
}

/// The full cassette library collection + single-level folders + currently loaded cassette index.
#[derive(Debug, Clone, Default)]
pub struct CassetteLibrary {
    pub cassettes: Vec<Cassette>,
    pub folders: Vec<ShelfFolder>,
    pub current_index: Option<usize>,
}

impl CassetteLibrary {
    pub fn current(&self) -> Option<&Cassette> {
        self.current_index.and_then(|i| self.cassettes.get(i))
    }

    pub fn current_mut(&mut self) -> Option<&mut Cassette> {
        self.current_index.and_then(|i| self.cassettes.get_mut(i))
    }

    pub fn add(&mut self, cassette: Cassette) -> usize {
        self.cassettes.push(cassette);
        self.cassettes.len() - 1
    }

    /// Returns `true` if any top-level cassette or folder has an explicit shelf grid coordinate.
    pub fn has_custom_shelf_layout(&self) -> bool {
        self.cassettes
            .iter()
            .any(|c| c.folder_id.is_none() && c.shelf_pos.is_some())
            || self.folders.iter().any(|f| f.shelf_pos.is_some())
    }

    /// Returns the folder index & reference matching `folder_id`.
    pub fn folder_by_id(&self, folder_id: &str) -> Option<(usize, &ShelfFolder)> {
        self.folders
            .iter()
            .enumerate()
            .find(|(_, f)| f.id == folder_id)
    }

    /// Returns the cassette indices belonging to `folder_id` in their display order.
    pub fn folder_cassettes(&self, folder_id: &str) -> Vec<usize> {
        self.cassettes
            .iter()
            .enumerate()
            .filter_map(|(i, c)| (c.folder_id.as_deref() == Some(folder_id)).then_some(i))
            .collect()
    }

    /// Returns the folder name if `cassette_idx` belongs to a folder.
    pub fn cassette_folder_name(&self, cassette_idx: usize) -> Option<&str> {
        let fid = self.cassettes.get(cassette_idx)?.folder_id.as_deref()?;
        self.folder_by_id(fid).map(|(_, f)| f.name.as_str())
    }

    /// Removes any folders that have zero remaining cassettes.
    pub fn prune_empty_folders(&mut self) {
        let used: std::collections::HashSet<&str> = self
            .cassettes
            .iter()
            .filter_map(|c| c.folder_id.as_deref())
            .collect();
        self.folders.retain(|f| used.contains(f.id.as_str()));
    }

    fn next_folder_id(&self) -> String {
        let mut n = 1usize;
        loop {
            let candidate = format!("folder-{n}");
            if !self.folders.iter().any(|f| f.id == candidate) {
                return candidate;
            }
            n += 1;
        }
    }

    /// Adds a cassette to the shelf. When a custom shelf layout or folders are active, places it
    /// right after the last occupied top-level slot so intentional gaps elsewhere are preserved.
    pub fn add_to_shelf(&mut self, mut cassette: Cassette, cols: usize) -> usize {
        let cols = cols.max(1);
        if self.has_custom_shelf_layout() || !self.folders.is_empty() {
            let layout = self.resolved_top_level_layout(cols);
            let next_slot = layout
                .iter()
                .map(|&(_, (r, c))| r * cols + c)
                .max()
                .map_or(0, |last| last + 1);
            cassette.shelf_pos = Some((next_slot / cols, next_slot % cols));
        }
        self.add(cassette)
    }

    /// Creates a new single-level shelf folder named `folder_name` containing `cassettes`,
    /// placed right after the last occupied top-level slot on the shelf.
    pub fn add_folder_with_cassettes(
        &mut self,
        folder_name: String,
        cassettes: Vec<Cassette>,
        cols: usize,
    ) -> Option<String> {
        if cassettes.is_empty() {
            return None;
        }
        let cols = cols.max(1);
        // Materialize existing top-level slots so the new folder appends cleanly at the end
        self.materialize_top_level_positions(cols);
        let layout = self.resolved_top_level_layout(cols);
        let next_slot = layout
            .iter()
            .map(|&(_, (r, c))| r * cols + c)
            .max()
            .map_or(0, |last| last + 1);

        let folder_id = self.next_folder_id();
        let trimmed = folder_name.trim();
        let name = if trimmed.is_empty() {
            "New Folder".to_string()
        } else {
            trimmed.to_string()
        };
        self.folders.push(ShelfFolder {
            id: folder_id.clone(),
            name,
            shelf_pos: Some((next_slot / cols, next_slot % cols)),
        });

        for mut c in cassettes {
            c.folder_id = Some(folder_id.clone());
            c.shelf_pos = None;
            self.add(c);
        }
        Some(folder_id)
    }

    pub fn remove(&mut self, index: usize) -> Option<Cassette> {
        if index >= self.cassettes.len() {
            return None;
        }
        let removed = self.cassettes.remove(index);
        self.current_index = match self.current_index {
            Some(cur) if cur == index => None,
            Some(cur) if cur > index => Some(cur - 1),
            other => other,
        };
        self.prune_empty_folders();
        if self.has_custom_shelf_layout() {
            self.trim_all_leading_empty_rows();
        }
        Some(removed)
    }

    /// Resolves a unique, collision-free `(row, col)` shelf position (with `col < cols`)
    /// for every cassette in `cassettes` (used when no folders are present / flat view).
    pub fn resolved_shelf_positions(cassettes: &[Cassette], cols: usize) -> Vec<(usize, usize)> {
        let cols = cols.max(1);
        let mut occupied = std::collections::HashSet::with_capacity(cassettes.len());
        let mut result = vec![(0usize, 0usize); cassettes.len()];
        let mut unassigned = Vec::new();

        for (idx, c) in cassettes.iter().enumerate() {
            if let Some((r, col)) = c.shelf_pos {
                if col < cols && occupied.insert((r, col)) {
                    result[idx] = (r, col);
                    continue;
                }
            }
            unassigned.push(idx);
        }

        for idx in unassigned {
            let start_slot = match cassettes[idx].shelf_pos {
                Some((r, col)) => r * cols + col.min(cols - 1),
                None => 0,
            };
            let mut slot = start_slot;
            while !occupied.insert((slot / cols, slot % cols)) {
                slot += 1;
            }
            result[idx] = (slot / cols, slot % cols);
        }
        result
    }

    /// Resolves a unique, collision-free `(ShelfItem, (row, col))` layout for all top-level items
    /// (loose cassettes with `folder_id == None` and single-level folders), sorted in reading order.
    pub fn resolved_top_level_layout(&self, cols: usize) -> Vec<(ShelfItem, (usize, usize))> {
        let cols = cols.max(1);
        let mut items: Vec<(ShelfItem, Option<(usize, usize)>)> = Vec::new();
        for (i, c) in self.cassettes.iter().enumerate() {
            if c.folder_id.is_none() {
                items.push((ShelfItem::Cassette(i), c.shelf_pos));
            }
        }
        for (f_idx, f) in self.folders.iter().enumerate() {
            items.push((ShelfItem::Folder(f_idx), f.shelf_pos));
        }

        let mut occupied = std::collections::HashSet::with_capacity(items.len());
        let mut result = vec![(0usize, 0usize); items.len()];
        let mut unassigned = Vec::new();

        for (idx, &(_, pos)) in items.iter().enumerate() {
            if let Some((r, col)) = pos {
                if col < cols && occupied.insert((r, col)) {
                    result[idx] = (r, col);
                    continue;
                }
            }
            unassigned.push(idx);
        }

        for idx in unassigned {
            let start_slot = match items[idx].1 {
                Some((r, col)) => r * cols + col.min(cols - 1),
                None => 0,
            };
            let mut slot = start_slot;
            while !occupied.insert((slot / cols, slot % cols)) {
                slot += 1;
            }
            result[idx] = (slot / cols, slot % cols);
        }

        let mut layout: Vec<(ShelfItem, (usize, usize))> = items
            .into_iter()
            .zip(result)
            .map(|((item, _), pos)| (item, pos))
            .collect();
        layout.sort_by_key(|&(_, pos)| pos);
        layout
    }

    /// Simulates moving `drag_idx` to `(target_row, target_col)` on a `cols`-column shelf.
    ///
    /// - `target_row < 0`: inserts `(-target_row)` new row(s) above row 0 (shifting every other
    ///   item down) and places `drag_idx` at `(0, target_col.min(cols - 1))`.
    /// - `target_row >= 0`: places `drag_idx` at `(target_row, target_col)`. If that cell is
    ///   occupied, displaces the item underneath (and any neighbors in cascade) toward the
    ///   nearest free shelf slot in reading order.
    /// - When `trim_leading_empty` is `true`, shifts rows upward so row 0 is never completely empty
    ///   (while preserving any interior empty rows between items).
    pub fn simulate_shelf_move(
        positions: &[(usize, usize)],
        drag_idx: usize,
        target_row: i32,
        target_col: usize,
        cols: usize,
        trim_leading_empty: bool,
    ) -> Vec<(usize, usize)> {
        let cols = cols.max(1);
        if drag_idx >= positions.len() {
            return positions.to_vec();
        }
        let tc = target_col.min(cols - 1);

        if target_row < 0 {
            let shift = (-target_row) as usize;
            let mut out: Vec<(usize, usize)> = positions
                .iter()
                .enumerate()
                .map(|(i, &(r, c))| {
                    if i == drag_idx {
                        (0, tc)
                    } else {
                        (r + shift, c.min(cols - 1))
                    }
                })
                .collect();
            if trim_leading_empty {
                Self::trim_positions_leading_empty(&mut out);
            }
            return out;
        }

        let tr = target_row as usize;
        let src = positions[drag_idx];
        if src == (tr, tc) {
            return positions.to_vec();
        }

        let max_row_before = positions.iter().map(|&(r, _)| r).max().unwrap_or(0);
        let existing_grid_end = (max_row_before + 1) * cols;

        let mut slot_to_idx: std::collections::BTreeMap<usize, usize> =
            std::collections::BTreeMap::new();
        for (i, &(r, c)) in positions.iter().enumerate() {
            if i != drag_idx {
                slot_to_idx.insert(r * cols + c.min(cols - 1), i);
            }
        }

        let src_slot = src.0 * cols + src.1.min(cols - 1);
        let dst_slot = tr * cols + tc;

        if !slot_to_idx.contains_key(&dst_slot) {
            slot_to_idx.insert(dst_slot, drag_idx);
        } else {
            Self::cascade_insert_into_map(
                &mut slot_to_idx,
                drag_idx,
                dst_slot,
                Some(src_slot),
                existing_grid_end,
            );
        }

        let mut out = vec![(0usize, 0usize); positions.len()];
        for (slot, idx) in slot_to_idx {
            out[idx] = (slot / cols, slot % cols);
        }
        if trim_leading_empty {
            Self::trim_positions_leading_empty(&mut out);
        }
        out
    }

    /// Simulates inserting a brand-new shelf item (e.g. a cassette dragged out of an open folder)
    /// into `(target_row, target_col)` among existing `positions`. Returns `(updated_existing, inserted_pos)`.
    pub fn simulate_shelf_insert(
        positions: &[(usize, usize)],
        target_row: i32,
        target_col: usize,
        cols: usize,
        trim_leading_empty: bool,
    ) -> (Vec<(usize, usize)>, (usize, usize)) {
        let cols = cols.max(1);
        let tc = target_col.min(cols - 1);

        if target_row < 0 {
            let shift = (-target_row) as usize;
            let mut out: Vec<(usize, usize)> = positions
                .iter()
                .map(|&(r, c)| (r + shift, c.min(cols - 1)))
                .collect();
            let mut inserted = (0, tc);
            if trim_leading_empty {
                let min_r = out.iter().map(|&(r, _)| r).min().unwrap_or(0).min(inserted.0);
                if min_r > 0 {
                    for (r, _) in &mut out {
                        *r -= min_r;
                    }
                    inserted.0 -= min_r;
                }
            }
            return (out, inserted);
        }

        let tr = target_row as usize;
        let max_row_before = positions.iter().map(|&(r, _)| r).max().unwrap_or(0);
        let existing_grid_end = (max_row_before + 1) * cols;

        let new_id = positions.len();
        let mut slot_to_idx: std::collections::BTreeMap<usize, usize> =
            std::collections::BTreeMap::new();
        for (i, &(r, c)) in positions.iter().enumerate() {
            slot_to_idx.insert(r * cols + c.min(cols - 1), i);
        }

        let dst_slot = tr * cols + tc;
        if !slot_to_idx.contains_key(&dst_slot) {
            slot_to_idx.insert(dst_slot, new_id);
        } else {
            Self::cascade_insert_into_map(
                &mut slot_to_idx,
                new_id,
                dst_slot,
                None,
                existing_grid_end,
            );
        }

        let mut out = vec![(0usize, 0usize); positions.len()];
        let mut inserted = (tr, tc);
        for (slot, idx) in slot_to_idx {
            let pos = (slot / cols, slot % cols);
            if idx == new_id {
                inserted = pos;
            } else {
                out[idx] = pos;
            }
        }
        if trim_leading_empty {
            let min_r = out.iter().map(|&(r, _)| r).min().unwrap_or(inserted.0).min(inserted.0);
            if min_r > 0 {
                for (r, _) in &mut out {
                    *r -= min_r;
                }
                inserted.0 -= min_r;
            }
        }
        (out, inserted)
    }

    fn cascade_insert_into_map(
        slot_to_idx: &mut std::collections::BTreeMap<usize, usize>,
        insert_id: usize,
        dst_slot: usize,
        src_slot: Option<usize>,
        existing_grid_end: usize,
    ) {
        let mut back_free = None;
        if dst_slot > 0 {
            for s in (0..dst_slot).rev() {
                if !slot_to_idx.contains_key(&s) {
                    back_free = Some(s);
                    break;
                }
            }
        }
        let mut fwd_free = dst_slot + 1;
        while slot_to_idx.contains_key(&fwd_free) {
            fwd_free += 1;
        }

        let fwd_dist = fwd_free - dst_slot;
        let fwd_creates_new_row = fwd_free >= existing_grid_end;
        let go_backward = match back_free {
            None => false,
            Some(bf) => {
                let back_dist = dst_slot - bf;
                if fwd_creates_new_row {
                    true
                } else if back_dist < fwd_dist {
                    true
                } else if fwd_dist < back_dist {
                    false
                } else {
                    src_slot.is_some_and(|src| src < dst_slot)
                }
            }
        };

        if go_backward {
            let bf = back_free.unwrap();
            for s in (bf + 1)..=dst_slot {
                if let Some(occ) = slot_to_idx.remove(&s) {
                    slot_to_idx.insert(s - 1, occ);
                }
            }
        } else {
            for s in (dst_slot..fwd_free).rev() {
                if let Some(occ) = slot_to_idx.remove(&s) {
                    slot_to_idx.insert(s + 1, occ);
                }
            }
        }
        slot_to_idx.insert(dst_slot, insert_id);
    }

    /// Convenience wrapper for moving a loose cassette by index (preserves existing API & tests).
    pub fn move_cassette_to_shelf(
        &mut self,
        drag_idx: usize,
        target_row: i32,
        target_col: usize,
        cols: usize,
    ) -> Option<Vec<usize>> {
        self.move_shelf_item(ShelfItem::Cassette(drag_idx), target_row, target_col, cols)
    }

    /// Commits a shelf drag-and-drop move for ANY top-level `ShelfItem` (loose cassette or folder),
    /// with cascading displacement if the target is occupied. Trims leading empty rows, reorders
    /// `cassettes` & `folders` into reading order, preserves `current_index`, and returns `new_to_old`.
    pub fn move_shelf_item(
        &mut self,
        item: ShelfItem,
        target_row: i32,
        target_col: usize,
        cols: usize,
    ) -> Option<Vec<usize>> {
        let cols = cols.max(1);
        let layout = self.resolved_top_level_layout(cols);
        let drag_slot_idx = layout.iter().position(|&(it, _)| it == item)?;
        let current_positions: Vec<(usize, usize)> = layout.iter().map(|&(_, pos)| pos).collect();
        let next_positions = Self::simulate_shelf_move(
            &current_positions,
            drag_slot_idx,
            target_row,
            target_col,
            cols,
            true,
        );
        if next_positions == current_positions {
            return None;
        }
        for (&(it, _), pos) in layout.iter().zip(next_positions) {
            self.set_item_shelf_pos(it, Some(pos));
        }
        Some(self.reorder_by_shelf_pos(cols))
    }

    /// Merges `dragged_cassette` onto loose `target_cassette` to create a single-level folder
    /// at `target_cassette`'s shelf position. Returns `Some((folder_id, new_to_old))`.
    pub fn create_folder_from_cassettes(
        &mut self,
        target_cassette: usize,
        dragged_cassette: usize,
        default_name: &str,
        cols: usize,
    ) -> Option<(String, Vec<usize>)> {
        if target_cassette == dragged_cassette
            || target_cassette >= self.cassettes.len()
            || dragged_cassette >= self.cassettes.len()
        {
            return None;
        }
        if self.cassettes[target_cassette].folder_id.is_some() {
            return None;
        }
        let cols = cols.max(1);
        self.materialize_top_level_positions(cols);
        let target_pos = self.cassettes[target_cassette].shelf_pos?;

        let folder_id = self.next_folder_id();
        let name = self
            .common_artist_name(target_cassette, dragged_cassette)
            .unwrap_or_else(|| {
                if default_name.trim().is_empty() {
                    "New Folder".to_string()
                } else {
                    default_name.trim().to_string()
                }
            });
        self.folders.push(ShelfFolder {
            id: folder_id.clone(),
            name,
            shelf_pos: Some(target_pos),
        });

        self.cassettes[target_cassette].folder_id = Some(folder_id.clone());
        self.cassettes[target_cassette].shelf_pos = None;
        self.cassettes[dragged_cassette].folder_id = Some(folder_id.clone());
        self.cassettes[dragged_cassette].shelf_pos = None;

        self.prune_empty_folders();
        self.trim_all_leading_empty_rows();

        // Ensure [target_cassette, dragged_cassette] order inside the new folder
        let perm = self.reorder_with_member_priority(cols, Some((&folder_id, vec![target_cassette, dragged_cassette])));
        Some((folder_id, perm))
    }

    /// Adds `cassette_idx` into existing single-level folder `folder_id` (appended at the end).
    pub fn add_cassette_to_folder(
        &mut self,
        cassette_idx: usize,
        folder_id: &str,
        cols: usize,
    ) -> Option<Vec<usize>> {
        if cassette_idx >= self.cassettes.len() || self.folder_by_id(folder_id).is_none() {
            return None;
        }
        if self.cassettes[cassette_idx].folder_id.as_deref() == Some(folder_id) {
            return None;
        }
        let cols = cols.max(1);
        self.materialize_top_level_positions(cols);

        let mut members = self.folder_cassettes(folder_id);
        members.push(cassette_idx);

        self.cassettes[cassette_idx].folder_id = Some(folder_id.to_string());
        self.cassettes[cassette_idx].shelf_pos = None;
        self.prune_empty_folders();
        self.trim_all_leading_empty_rows();

        Some(self.reorder_with_member_priority(cols, Some((folder_id, members))))
    }

    /// Extracts `cassette_idx` out of its folder directly onto `(target_row, target_col)` on the
    /// main shelf (with cascading displacement if occupied, or inserting a top/bottom row).
    pub fn extract_cassette_to_shelf(
        &mut self,
        cassette_idx: usize,
        target_row: i32,
        target_col: usize,
        cols: usize,
    ) -> Option<Vec<usize>> {
        if cassette_idx >= self.cassettes.len() {
            return None;
        }
        let old_fid = self.cassettes[cassette_idx].folder_id.clone()?;
        let cols = cols.max(1);
        self.materialize_top_level_positions(cols);

        let was_only_member = self.folder_cassettes(&old_fid).len() <= 1;
        let old_folder_pos = self.folder_by_id(&old_fid).and_then(|(_, f)| f.shelf_pos);

        self.cassettes[cassette_idx].folder_id = None;
        if was_only_member {
            self.prune_empty_folders();
        }

        let layout = self.resolved_top_level_layout(cols);
        // Remove the newly freed cassette from layout before inserting it at the desired target
        let existing: Vec<(ShelfItem, (usize, usize))> = layout
            .into_iter()
            .filter(|&(it, _)| it != ShelfItem::Cassette(cassette_idx))
            .collect();
        let existing_positions: Vec<(usize, usize)> = existing.iter().map(|&(_, p)| p).collect();

        if was_only_member {
            if let Some(src_pos) = old_folder_pos {
                let mut with_src = existing_positions;
                let drag_pos_idx = with_src.len();
                with_src.push(src_pos);
                let next = Self::simulate_shelf_move(
                    &with_src,
                    drag_pos_idx,
                    target_row,
                    target_col,
                    cols,
                    true,
                );
                for (&(it, _), &pos) in existing.iter().zip(&next[..drag_pos_idx]) {
                    self.set_item_shelf_pos(it, Some(pos));
                }
                self.cassettes[cassette_idx].shelf_pos = Some(next[drag_pos_idx]);
                return Some(self.reorder_by_shelf_pos(cols));
            }
        }

        let (updated_existing, inserted_pos) =
            Self::simulate_shelf_insert(&existing_positions, target_row, target_col, cols, true);
        for (&(it, _), pos) in existing.iter().zip(updated_existing) {
            self.set_item_shelf_pos(it, Some(pos));
        }
        self.cassettes[cassette_idx].shelf_pos = Some(inserted_pos);
        Some(self.reorder_by_shelf_pos(cols))
    }

    /// Moves `cassette_idx` out of its folder onto the first available slot on the main shelf.
    pub fn remove_cassette_from_folder(
        &mut self,
        cassette_idx: usize,
        cols: usize,
    ) -> Option<Vec<usize>> {
        if cassette_idx >= self.cassettes.len() {
            return None;
        }
        let old_fid = self.cassettes[cassette_idx].folder_id.clone()?;
        let cols = cols.max(1);
        self.materialize_top_level_positions(cols);

        let folder_pos = self.folder_by_id(&old_fid).and_then(|(_, f)| f.shelf_pos);
        let was_only_member = self.folder_cassettes(&old_fid).len() <= 1;

        self.cassettes[cassette_idx].folder_id = None;
        if was_only_member {
            self.prune_empty_folders();
            self.cassettes[cassette_idx].shelf_pos = folder_pos;
            return Some(self.reorder_by_shelf_pos(cols));
        }

        // Find the first free slot starting right after the folder's position
        let occupied: std::collections::HashSet<(usize, usize)> = self
            .resolved_top_level_layout(cols)
            .into_iter()
            .filter(|&(it, _)| it != ShelfItem::Cassette(cassette_idx))
            .map(|(_, pos)| pos)
            .collect();
        let start_slot = folder_pos.map_or(0, |(r, c)| r * cols + c + 1);
        let mut slot = start_slot;
        while occupied.contains(&(slot / cols, slot % cols)) {
            slot += 1;
        }
        self.cassettes[cassette_idx].shelf_pos = Some((slot / cols, slot % cols));
        Some(self.reorder_by_shelf_pos(cols))
    }

    /// Returns the shared primary artist of two cassettes if both have one and they match
    /// (case- and accent-insensitively).
    pub fn common_artist_name(&self, idx_a: usize, idx_b: usize) -> Option<String> {
        let a = self.cassettes.get(idx_a)?.primary_artist()?;
        let b = self.cassettes.get(idx_b)?.primary_artist()?;
        if crate::search::fold_text(&a) == crate::search::fold_text(&b) {
            Some(a)
        } else {
            None
        }
    }

    /// Returns `true` if the cassettes inside `folder_id` are already in alphabetical order.
    pub fn folder_is_sorted(&self, folder_id: &str) -> bool {
        let members = self.folder_cassettes(folder_id);
        if members.len() <= 1 {
            return true;
        }
        let mut prev = crate::search::fold_text(self.cassettes[members[0]].display_name());
        for &idx in &members[1..] {
            let cur = crate::search::fold_text(self.cassettes[idx].display_name());
            if cur < prev {
                return false;
            }
            prev = cur;
        }
        true
    }

    /// Sorts the cassettes inside `folder_id` alphabetically by display name (case- and
    /// accent-insensitive), preserving `current_index` and returning `new_to_old`.
    pub fn sort_folder_alphabetically(
        &mut self,
        folder_id: &str,
        cols: usize,
    ) -> Option<Vec<usize>> {
        let mut members = self.folder_cassettes(folder_id);
        if members.len() <= 1 || self.folder_is_sorted(folder_id) {
            return None;
        }
        members.sort_by_key(|&idx| crate::search::fold_text(self.cassettes[idx].display_name()));
        Some(self.reorder_with_member_priority(cols, Some((folder_id, members))))
    }

    /// Reorders `dragged_idx` to `target_slot_in_folder` inside `folder_id`.
    pub fn reorder_in_folder(
        &mut self,
        folder_id: &str,
        dragged_idx: usize,
        target_slot_in_folder: usize,
        cols: usize,
    ) -> Option<Vec<usize>> {
        let mut members = self.folder_cassettes(folder_id);
        let from = members.iter().position(|&i| i == dragged_idx)?;
        let to = target_slot_in_folder.min(members.len().saturating_sub(1));
        if from == to {
            return None;
        }
        let item = members.remove(from);
        members.insert(to, item);
        Some(self.reorder_with_member_priority(cols, Some((folder_id, members))))
    }

    /// Renames a folder. Returns `true` if the name changed.
    pub fn rename_folder(&mut self, folder_id: &str, new_name: &str) -> bool {
        let trimmed = new_name.trim();
        let final_name = if trimmed.is_empty() { "Folder" } else { trimmed };
        if let Some(folder) = self.folders.iter_mut().find(|f| f.id == folder_id) {
            if folder.name != final_name {
                folder.name = final_name.to_string();
                return true;
            }
        }
        false
    }

    /// Dissolves a folder, releasing all its cassettes back onto the main shelf starting at the
    /// folder's old position and cascading forward into free slots.
    pub fn ungroup_folder(&mut self, folder_id: &str, cols: usize) -> Option<Vec<usize>> {
        let cols = cols.max(1);
        self.materialize_top_level_positions(cols);
        let folder_idx = self.folders.iter().position(|f| f.id == folder_id)?;
        let start_pos = self.folders[folder_idx].shelf_pos.unwrap_or((0, 0));
        let members = self.folder_cassettes(folder_id);
        self.folders.remove(folder_idx);

        let mut occupied: std::collections::HashSet<(usize, usize)> = self
            .cassettes
            .iter()
            .filter(|c| c.folder_id.is_none())
            .filter_map(|c| c.shelf_pos)
            .chain(self.folders.iter().filter_map(|f| f.shelf_pos))
            .collect();

        let mut slot = start_pos.0 * cols + start_pos.1;
        for c_idx in members {
            while occupied.contains(&(slot / cols, slot % cols)) {
                slot += 1;
            }
            let pos = (slot / cols, slot % cols);
            occupied.insert(pos);
            self.cassettes[c_idx].folder_id = None;
            self.cassettes[c_idx].shelf_pos = Some(pos);
            slot += 1;
        }

        self.trim_all_leading_empty_rows();
        Some(self.reorder_by_shelf_pos(cols))
    }

    /// Ensures all custom shelf coordinates fit within `0..cols` without collisions (used when the
    /// user changes the gallery column count). Returns `Some(new_to_old)` if any position changed.
    pub fn normalize_shelf_for_columns(&mut self, cols: usize) -> Option<Vec<usize>> {
        if !self.has_custom_shelf_layout() {
            return None;
        }
        let cols = cols.max(1);
        let layout = self.resolved_top_level_layout(cols);
        let mut positions: Vec<(usize, usize)> = layout.iter().map(|&(_, p)| p).collect();
        Self::trim_positions_leading_empty(&mut positions);

        let changed = layout.iter().zip(&positions).any(|(&(it, _), &p)| {
            self.get_item_shelf_pos(it) != Some(p)
        });
        if !changed {
            return None;
        }
        for (&(it, _), pos) in layout.iter().zip(positions) {
            self.set_item_shelf_pos(it, Some(pos));
        }
        Some(self.reorder_by_shelf_pos(cols))
    }

    fn materialize_top_level_positions(&mut self, cols: usize) {
        let layout = self.resolved_top_level_layout(cols);
        for (it, pos) in layout {
            self.set_item_shelf_pos(it, Some(pos));
        }
    }

    fn get_item_shelf_pos(&self, item: ShelfItem) -> Option<(usize, usize)> {
        match item {
            ShelfItem::Cassette(i) => self.cassettes.get(i).and_then(|c| c.shelf_pos),
            ShelfItem::Folder(f) => self.folders.get(f).and_then(|fo| fo.shelf_pos),
        }
    }

    fn set_item_shelf_pos(&mut self, item: ShelfItem, pos: Option<(usize, usize)>) {
        match item {
            ShelfItem::Cassette(i) => {
                if let Some(c) = self.cassettes.get_mut(i) {
                    c.shelf_pos = pos;
                }
            }
            ShelfItem::Folder(f) => {
                if let Some(fo) = self.folders.get_mut(f) {
                    fo.shelf_pos = pos;
                }
            }
        }
    }

    fn trim_positions_leading_empty(positions: &mut [(usize, usize)]) {
        if let Some(min_row) = positions.iter().map(|&(r, _)| r).min() {
            if min_row > 0 {
                for (r, _) in positions.iter_mut() {
                    *r -= min_row;
                }
            }
        }
    }

    fn trim_all_leading_empty_rows(&mut self) {
        let min_row = self
            .cassettes
            .iter()
            .filter(|c| c.folder_id.is_none())
            .filter_map(|c| c.shelf_pos.map(|(r, _)| r))
            .chain(self.folders.iter().filter_map(|f| f.shelf_pos.map(|(r, _)| r)))
            .min();
        if let Some(min_r) = min_row.filter(|&r| r > 0) {
            for c in &mut self.cassettes {
                if c.folder_id.is_none() {
                    if let Some((r, col)) = c.shelf_pos {
                        c.shelf_pos = Some((r - min_r, col));
                    }
                }
            }
            for f in &mut self.folders {
                if let Some((r, col)) = f.shelf_pos {
                    f.shelf_pos = Some((r - min_r, col));
                }
            }
        }
    }

    fn reorder_by_shelf_pos(&mut self, cols: usize) -> Vec<usize> {
        self.reorder_with_member_priority(cols, None)
    }

    /// Reorders `self.cassettes` and `self.folders` in visual reading order `(row, col)`.
    /// Cassettes inside folders appear in the exact order of their folder's position (preserving
    /// relative member order, or using `override_folder_members` for a specific folder).
    fn reorder_with_member_priority(
        &mut self,
        cols: usize,
        override_folder_members: Option<(&str, Vec<usize>)>,
    ) -> Vec<usize> {
        let layout = self.resolved_top_level_layout(cols);
        let mut new_cassette_order: Vec<usize> = Vec::with_capacity(self.cassettes.len());
        let mut new_folder_order: Vec<usize> = Vec::with_capacity(self.folders.len());

        for (item, _) in layout {
            match item {
                ShelfItem::Cassette(c_idx) => new_cassette_order.push(c_idx),
                ShelfItem::Folder(f_idx) => {
                    new_folder_order.push(f_idx);
                    let fid = &self.folders[f_idx].id;
                    if let Some((ovr_fid, ref members)) = override_folder_members {
                        if ovr_fid == fid.as_str() {
                            new_cassette_order.extend_from_slice(members);
                            continue;
                        }
                    }
                    new_cassette_order.extend(self.folder_cassettes(fid));
                }
            }
        }

        // Reorder folders
        let mut old_folders: Vec<Option<ShelfFolder>> =
            self.folders.drain(..).map(Some).collect();
        for f_idx in new_folder_order {
            if let Some(f) = old_folders[f_idx].take() {
                self.folders.push(f);
            }
        }

        // Reorder cassettes & preserve `current_index`
        let prev_cur = self.current_index;
        self.current_index = None;
        let mut old_cassettes: Vec<Option<Cassette>> =
            self.cassettes.drain(..).map(Some).collect();
        let mut new_to_old = Vec::with_capacity(new_cassette_order.len());
        for (new_idx, old_idx) in new_cassette_order.into_iter().enumerate() {
            if let Some(c) = old_cassettes[old_idx].take() {
                if prev_cur == Some(old_idx) {
                    self.current_index = Some(new_idx);
                }
                new_to_old.push(old_idx);
                self.cassettes.push(c);
            }
        }
        new_to_old
    }

    /// Returns `true` if `cassettes` are already in case- and accent-insensitive alphabetical order.
    pub fn cassettes_are_sorted(cassettes: &[Cassette]) -> bool {
        if cassettes.len() <= 1 {
            return true;
        }
        let mut prev = crate::search::fold_text(cassettes[0].display_name());
        for c in &cassettes[1..] {
            let cur = crate::search::fold_text(c.display_name());
            if cur < prev {
                return false;
            }
            prev = cur;
        }
        true
    }

    /// Returns `true` if top-level items (loose cassettes & folders) AND cassettes inside every
    /// folder are already in case- and accent-insensitive alphabetical order.
    pub fn is_sorted_alphabetically(&self) -> bool {
        self.is_sorted_alphabetically_with_columns(4)
    }

    pub fn is_sorted_alphabetically_with_columns(&self, cols: usize) -> bool {
        if self.folders.is_empty() {
            return Self::cassettes_are_sorted(&self.cassettes);
        }
        let layout = self.resolved_top_level_layout(cols);
        let mut prev_top: Option<String> = None;
        for (item, _) in layout {
            let name = match item {
                ShelfItem::Cassette(i) => crate::search::fold_text(self.cassettes[i].display_name()),
                ShelfItem::Folder(f) => crate::search::fold_text(&self.folders[f].name),
            };
            if let Some(ref p) = prev_top {
                if name < *p {
                    return false;
                }
            }
            prev_top = Some(name);
        }
        for folder in &self.folders {
            let members = self.folder_cassettes(&folder.id);
            let mut prev_m: Option<String> = None;
            for idx in members {
                let key = crate::search::fold_text(self.cassettes[idx].display_name());
                if let Some(ref p) = prev_m {
                    if key < *p {
                        return false;
                    }
                }
                prev_m = Some(key);
            }
        }
        true
    }

    /// Stably sorts all top-level items (loose cassettes & folders) alphabetically by display name,
    /// also sorts cassettes inside each folder, packs the main shelf densely (clearing gaps),
    /// preserves `current_index`, and returns the `new_to_old` permutation for GPU cache remapping.
    pub fn sort_alphabetically(&mut self) -> Vec<usize> {
        self.sort_alphabetically_with_columns(4)
    }

    pub fn sort_alphabetically_with_columns(&mut self, cols: usize) -> Vec<usize> {
        let cols = cols.max(1);
        if self.folders.is_empty() {
            let mut indexed: Vec<(usize, String, Cassette)> = self
                .cassettes
                .drain(..)
                .enumerate()
                .map(|(i, mut c)| {
                    c.shelf_pos = None;
                    let key = crate::search::fold_text(c.display_name());
                    (i, key, c)
                })
                .collect();
            indexed.sort_by(|a, b| a.1.cmp(&b.1));
            let prev_cur = self.current_index;
            self.current_index = None;
            let mut new_to_old = Vec::with_capacity(indexed.len());
            for (new_idx, (old_idx, _, c)) in indexed.into_iter().enumerate() {
                if prev_cur == Some(old_idx) {
                    self.current_index = Some(new_idx);
                }
                new_to_old.push(old_idx);
                self.cassettes.push(c);
            }
            return new_to_old;
        }

        // Build sorted top-level list mixing loose cassettes and folders by name
        let mut top_entries: Vec<(String, ShelfItem)> = Vec::new();
        for (i, c) in self.cassettes.iter().enumerate() {
            if c.folder_id.is_none() {
                top_entries.push((crate::search::fold_text(c.display_name()), ShelfItem::Cassette(i)));
            }
        }
        for (f_idx, f) in self.folders.iter().enumerate() {
            top_entries.push((crate::search::fold_text(&f.name), ShelfItem::Folder(f_idx)));
        }
        top_entries.sort_by(|a, b| a.0.cmp(&b.0));

        // Pack densely into 0..top_entries.len()
        for (slot, &(_, item)) in top_entries.iter().enumerate() {
            self.set_item_shelf_pos(item, Some((slot / cols, slot % cols)));
        }

        // Also sort members inside each folder alphabetically
        let mut new_cassette_order: Vec<usize> = Vec::with_capacity(self.cassettes.len());
        let mut new_folder_order: Vec<usize> = Vec::with_capacity(self.folders.len());
        for (_, item) in top_entries {
            match item {
                ShelfItem::Cassette(i) => new_cassette_order.push(i),
                ShelfItem::Folder(f_idx) => {
                    new_folder_order.push(f_idx);
                    let mut members: Vec<(String, usize)> = self
                        .folder_cassettes(&self.folders[f_idx].id)
                        .into_iter()
                        .map(|i| (crate::search::fold_text(self.cassettes[i].display_name()), i))
                        .collect();
                    members.sort_by(|a, b| a.0.cmp(&b.0));
                    new_cassette_order.extend(members.into_iter().map(|(_, i)| i));
                }
            }
        }

        let mut old_folders: Vec<Option<ShelfFolder>> = self.folders.drain(..).map(Some).collect();
        for f_idx in new_folder_order {
            if let Some(f) = old_folders[f_idx].take() {
                self.folders.push(f);
            }
        }

        let prev_cur = self.current_index;
        self.current_index = None;
        let mut old_cassettes: Vec<Option<Cassette>> = self.cassettes.drain(..).map(Some).collect();
        let mut new_to_old = Vec::with_capacity(new_cassette_order.len());
        for (new_idx, old_idx) in new_cassette_order.into_iter().enumerate() {
            if let Some(c) = old_cassettes[old_idx].take() {
                if prev_cur == Some(old_idx) {
                    self.current_index = Some(new_idx);
                }
                new_to_old.push(old_idx);
                self.cassettes.push(c);
            }
        }
        new_to_old
    }
}
