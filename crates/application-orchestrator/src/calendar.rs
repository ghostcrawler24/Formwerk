//! Dates and times in UTC as text, without a calendar dependency: the standard library knows
//! no local time zone. „Zuletzt verwendet“, the Provenance Log of the AI (#227), the usage
//! of the AI by day (#231) and the times of the issues of GitHub (#413) use them.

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

/// The point in time `text` names in RFC 3339, e.g. `2026-10-18T09:30:00Z` or
/// `2026-10-18T11:30:00.5+02:00`, as whole seconds since 1970-01-01 in UTC and the
/// nanoseconds after them, so that two times compare whatever their notation (issues of
/// GitHub against merges, #413); `None` for any other text.
pub(crate) fn rfc3339_instant(text: &str) -> Option<(i64, u32)> {
    let bytes = text.as_bytes();
    let separated =
        |at: usize, separators: &[u8]| bytes.get(at).is_some_and(|byte| separators.contains(byte));
    if !(separated(4, b"-")
        && separated(7, b"-")
        && separated(10, b"Tt ")
        && separated(13, b":")
        && separated(16, b":"))
    {
        return None;
    }
    let (year, month, day) = (
        digits(&text[..4])?,
        digits(&text[5..7])?,
        digits(&text[8..10])?,
    );
    let (hour, minute, second) = (
        digits(&text[11..13])?,
        digits(&text[14..16])?,
        digits(text.get(17..19)?)?,
    );
    let mut rest = &text[19..];
    let mut nanos = 0;
    if let Some(fraction) = rest.strip_prefix('.') {
        let length = fraction.bytes().take_while(u8::is_ascii_digit).count();
        // Nanoseconds: the first nine digits, filled up with zeros.
        let kept = &fraction[..length.min(9)];
        nanos = u32::try_from(digits(kept)?).ok()? * 10_u32.pow(9 - kept.len() as u32);
        rest = &fraction[length..];
    }
    let offset = match rest.as_bytes() {
        b"Z" | b"z" => 0,
        [sign @ (b'+' | b'-'), _, _, b':', _, _] => {
            let offset = digits(&rest[1..3])? * 3_600 + digits(&rest[4..6])? * 60;
            if *sign == b'-' { -offset } else { offset }
        }
        _ => return None,
    };
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 {
        return None;
    }
    let seconds = days_from_civil(year, month, day) * 86_400 + hour * 3_600 + minute * 60 + second;
    Some((seconds - offset, nanos))
}

/// `text` as a number if it is one or more ASCII digits.
fn digits(text: &str) -> Option<i64> {
    (!text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| text.parse().ok())
        .flatten()
}

/// The days from 1970-01-01 to the day `day` of `month` in `year` of the proleptic Gregorian
/// calendar, after Howard Hinnant's `days_from_civil`.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = year - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let shifted_month = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}
