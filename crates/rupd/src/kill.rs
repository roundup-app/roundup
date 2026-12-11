//! T9432b: a kill date begins at local midnight on the Daemon's clock.
use jiff::{civil::Date, tz::TimeZone};

/// Unix milliseconds at the start of `date` (`YYYY-MM-DD`) in the Daemon's time zone.
pub(crate) fn starts_at(date: &str) -> Option<i64> {
    let day: Date = date.parse().ok()?;
    let start = day.to_zoned_datetime(TimeZone::system()).ok()?;
    Some(start.timestamp().as_millisecond())
}
