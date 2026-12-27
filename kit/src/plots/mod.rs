//! Charts of distributions, relations, flows and parts, on one shared board.
//!
//! How values are spread: [`Histogram`], [`DensityPlot`], [`BoxPlot`], [`ViolinPlot`],
//! [`BeeswarmPlot`], [`RidgePlot`]. How they relate: [`ScatterPlot`], [`DumbbellPlot`],
//! [`BulletChart`], [`BumpChart`], [`StreamChart`], [`MarimekkoChart`]. Where they go:
//! [`SankeyChart`], [`ChordChart`], [`SunburstChart`], [`PolarAreaChart`]. In rows and cells:
//! [`ConfusionMatrix`], [`BarRace`], [`DotMatrix`].
//!
//! Every one takes what the other charts of the kit take (a header, loading, error and empty
//! states, a data theme, a value format), keeps the mark a person is on in the app's `active`,
//! and is walked with the arrow keys once it has `on_active`.

mod board;
mod cells;
mod flow;
mod relate;
mod spread;
mod stats;

pub use cells::{BarRace, ConfusionMatrix, DotMatrix, RaceBar};
pub use flow::{
    ChordChart, FlowLink, PolarAreaChart, PolarPart, SankeyChart, SunburstChart, SunburstNode,
};
pub use relate::{
    BulletChart, BulletRow, BumpChart, BumpLine, DumbbellPlot, DumbbellRow, MarimekkoChart,
    MarimekkoColumn, ScatterPlot, ScatterPoint, ScatterSeries, StreamChart, StreamSeries,
};
pub use spread::{
    BeeswarmPlot, BoxPlot, DensityPlot, Histogram, RidgePlot, SampleGroup, ViolinPlot,
};
pub use stats::{FiveNumbers, bins_of, density, five_numbers, quantile};
