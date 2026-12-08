//! Content: the things a page says. Type, quotes, code and keys, lists and tables, trees,
//! timelines and notes, pictures, video and logos, one doc page per catalog entry.

mod data;
mod media;
mod words;

use std::collections::BTreeSet;

use weft::{Cx, El, Picture, Video};
use weft_kit::{MediaModel, TableModel, Text, TextInk, TypeSize, ZoomPanModel};

use crate::App;

pub use data::{check_tree, table, tree, tree_table};
pub use media::{
    compare_image, image_zoom, logo, logo_cloud, media, media_players, og_card, photo_viewer,
    photo_viewer_overlay,
};
pub use words::{
    block_quote, description_list, heading, inline_code, kbd, list, note, spoiler, text, timeline,
};

/// The demo models of the Content pages: `App::foundation_layout.content`.
pub struct ContentState {
    /// The pictures the media pages show: a colour chart, the weft mark, and bytes that are not
    /// a picture (what a broken download looks like).
    pub chart: Picture,
    pub mark: Picture,
    pub broken: Picture,
    /// BlockQuote: what its source link did.
    pub quote_note: String,
    /// List: the row picked.
    pub list_pick: usize,
    /// Table: the crates table, the order its rows show in, what was done last, the cell being
    /// edited; and the orders table with search, pages and a column menu.
    pub crates: Vec<data::Crate>,
    pub crates_table: TableModel,
    pub crates_order: Vec<usize>,
    pub crates_edit: String,
    pub crates_note: String,
    pub orders_table: TableModel,
    /// Tree: the chapters, the files, and what was done last.
    pub outline: weft_kit::TreeModel,
    pub files: weft_kit::TreeModel,
    pub tree_note: String,
    /// TreeTable: the rows opened.
    pub tree_table_open: Vec<String>,
    /// CheckTree: the branches opened and the leaves checked.
    pub check_open: Vec<String>,
    pub checked: BTreeSet<String>,
    /// Media: the lightbox and its zoom.
    pub media_open: bool,
    pub media_zoom: ZoomPanModel,
    /// MediaPlayers: the clip, the player's and the bar's models, and what was done last.
    pub clip: Video,
    pub player: MediaModel,
    pub bar: MediaModel,
    pub player_note: String,
    /// CompareImage: where the divider is.
    pub compare: f32,
    /// ImageZoom: the zoom and pan.
    pub zoom: ZoomPanModel,
    /// PhotoViewer: the photo shown, whether the lightbox is open, and its zoom.
    pub photo: usize,
    pub photo_open: bool,
    pub photo_zoom: f32,
    /// Logo: what a pressed logo did.
    pub logo_note: String,
    /// OgCard: whether the preview is loading, and what pressing it did.
    pub og_loading: bool,
    pub og_note: String,
    /// Spoiler: whether each secret shows.
    pub spoiler_key: bool,
    pub spoiler_words: bool,
}

impl Default for ContentState {
    fn default() -> ContentState {
        let crates = data::crates();
        let crates_order = (0..crates.len()).collect();
        ContentState {
            chart: Picture::from_bytes(
                include_bytes!("../../../../../gallery/assets/swatch.png").to_vec(),
            ),
            mark: Picture::from_bytes(
                include_bytes!("../../../../../gallery/assets/icon/weft-256.png").to_vec(),
            ),
            broken: Picture::from_bytes(b"not a picture".to_vec()),
            quote_note: "Source not opened yet".into(),
            list_pick: 0,
            crates_table: TableModel::new(&data::crate_columns(), true),
            crates,
            crates_order,
            crates_edit: String::new(),
            crates_note: "Nothing chosen yet".into(),
            orders_table: TableModel::new(&data::order_columns(), false),
            outline: data::outline_model(),
            files: data::files_model(),
            tree_note: "Nothing opened yet".into(),
            tree_table_open: vec!["kit".into()],
            check_open: vec!["crates".into(), "targets".into()],
            checked: ["kit".to_string(), "core".to_string()].into(),
            media_open: false,
            media_zoom: ZoomPanModel::new(),
            clip: Video::from_file(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../gallery/assets/sample.mp4"
            ))
            .looping(true),
            player: MediaModel::new(),
            bar: MediaModel::new(),
            player_note: "Nothing pressed yet".into(),
            compare: 0.5,
            zoom: ZoomPanModel::new(),
            photo: 0,
            photo_open: false,
            photo_zoom: 1.0,
            logo_note: "No logo pressed yet".into(),
            og_loading: false,
            og_note: "Not opened yet".into(),
            spoiler_key: false,
            spoiler_words: false,
        }
    }
}

/// A muted line keyed `key` that says what a demo did.
fn readout(cx: &Cx, key: &str, words: impl Into<String>) -> El<App> {
    Text::new(words)
        .size(TypeSize::Sm)
        .ink(TextInk::Muted)
        .build(cx)
        .key(key)
}
