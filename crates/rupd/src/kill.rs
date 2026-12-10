//! T9432b: a kill date begins at local midnight on the Daemon's clock.
use chrono::{Local, NaiveDate, TimeZone};

/// Unix milliseconds at the start of `date` (`YYYY-MM-DD`) in the Daemon's time zone.
pub(crate) fn starts_at(date: &str) -> Option<i64> {
    let midnight = NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .ok()?
        .and_hms_opt(0, 0, 0)?;
    Some(
        Local
            .from_local_datetime(&midnight)
            .earliest()?
            .timestamp_millis(),
    )
}
