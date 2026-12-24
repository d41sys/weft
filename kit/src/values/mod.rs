//! Values as people read them: a time ago, a file size, a price, a change, a shortened name.

mod numbers;
mod words;

pub use numbers::{Countdown, Delta, DeltaLabels, Measure, Price, StatNumber, Trend, split_minor};
pub(crate) use numbers::{Face, rolling, written};
pub use words::{
    AgoUnit, DurationText, FileSize, FileUnits, HashAddress, MiddleTruncate, NameList,
    NameListLabels, PluralWords, TimeAgo, TimeAgoLabels, TimeUnits, duration_parts,
    file_size_parts, join_names, shorten_middle, time_ago, time_ago_next_change,
};
