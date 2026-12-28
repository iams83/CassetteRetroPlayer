pub mod cassette;
pub mod design;
pub mod settings;
pub mod side;
pub mod track;

pub use cassette::Cassette;
pub use design::{CassetteDesign, CassetteDesignModel, LabelShape, RgbColor, ShellStyle};
pub use settings::{
    AutoReverse, CassetteLibrary, DeckSettings, RecordSource, ShelfFolder, ShelfItem, TapeType,
    TransportStatus,
};
pub use side::{CassetteSide, Side};
pub use track::{BLANK_FRAME_SECONDS, FRAME_SAMPLES, Track, TrackMetadata};
