//! Choosing a month, a week, a quarter, a time slot, a time zone or a length of time.

mod clock;
mod days;
mod period;
mod pickers;
mod slots;

pub use clock::{Clock, ClockModel, ClockPicker, ClockPickerLabels, ClockStage};
pub use days::{DatePresets, DateTile, WeekStrip, WeekStripModel, YearInDays};
pub use period::{
    DatePreset, MonthValue, Period, QuarterValue, WeekValue, YearValue, day_of_year, week_start_of,
    weeks_in_year,
};
pub use pickers::{
    MonthPicker, PeriodLabels, PeriodModel, PeriodRange, QuarterPicker, WeekPicker, YearPicker,
};
pub use slots::{
    DurationInput, DurationModel, DurationUnits, SlotGroup, TimeSlot, TimeSlots, TimeZone,
    TimeZoneModel, TimeZoneSelect, format_duration, offset_words, parse_duration, search_zones,
};

/// The kit's switch for a page of a calendar: it slides from the side it was turned to, and
/// plays nothing on a page nobody has turned yet, so nothing moves on first sight.
fn page_in<S>(key: String, turned: i8, t: &weft::Theme, content: weft::El<S>) -> weft::El<S> {
    use crate::look::{Travel, quick, switch_in};
    match turned {
        1 => switch_in(key, Travel::Forward, t, content),
        -1 => switch_in(key, Travel::Back, t, content),
        _ => content
            .key(key)
            .exit(weft::Transition::fade(quick(t)).scale(0.98)),
    }
}
