//! The looks an app can choose between for the blocks of a message. Each is drawn from the
//! theme's tokens, so a variant follows the theme as the default does.

/// How a block quote is set apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Quote {
    /// A bar at the left edge, and the text moved in from it.
    #[default]
    Bar,
    /// A soft panel behind the text, with no bar.
    Soft,
}

/// When the strip over a block of code (its language, the button that copies it) is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CodeHeader {
    /// A strip above the code, always.
    #[default]
    Always,
    /// A small strip over the corner of the code, shown while the pointer is over the block or
    /// something in it has the focus.
    Hover,
    /// No strip: the code alone.
    Never,
}

/// How the cells of a table are ruled.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TableRules {
    /// A line round every cell and round the table, with the header on a tint of its own.
    #[default]
    Grid,
    /// One line, under the header; no tints and no box.
    HeadLine,
}

/// The looks of the blocks of a `Markdown`, set with `Markdown::style`. The default is
/// `MdStyle::default()`: a bar quote, a bordered block of code with its strip always shown,
/// and a grid table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MdStyle {
    /// How block quotes are drawn.
    pub quote: Quote,
    /// A block of code has a line round it.
    pub code_border: bool,
    /// When the header strip above a code block is shown.
    pub code_header: CodeHeader,
    /// How table cells are ruled.
    pub table_rules: TableRules,
}

impl Default for MdStyle {
    fn default() -> MdStyle {
        MdStyle {
            quote: Quote::Bar,
            code_border: true,
            code_header: CodeHeader::Always,
            table_rules: TableRules::Grid,
        }
    }
}
