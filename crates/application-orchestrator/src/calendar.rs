//! Dates and times in UTC as text, without a calendar dependency: the standard library knows
//! no local time zone. „Zuletzt verwendet“, the Provenance Log of the AI (#227) and the usage
//! of the AI by day (#231) use them.

use std::time::{SystemTime, UNIX_EPOCH};

/// `time` in UTC as RFC 3339 with whole seconds, e.g. `2026-10-18T09:30:00Z`.
pub(crate) fn rfc3339_utc(time: SystemTime) -> String {
    let seconds = seconds(time);
    let second_of_day = seconds % 86_400;
    format!(
        "{}T{:02}:{:02}:{:02}Z",
        utc_date(time),
        second_of_day / 3_600,
        second_of_day % 3_600 / 60,
        second_of_day % 60
    )
}

/// The day of `time` in UTC, `YYYY-MM-DD`.
pub(crate) fn utc_date(time: SystemTime) -> String {
    let (year, month, day) = civil_from_days((seconds(time) / 86_400) as i64);
    format!("{year:04}-{month:02}-{day:02}")
}

/// The whole seconds of `time` since 1970-01-01 (0 before).
fn seconds(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

/// Date in the proleptic Gregorian calendar of the day `days` after 1970-01-01, after
/// Howard Hinnant's `civil_from_days`.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month as u32, day as u32)
}
