//! Date helpers: today's date, relative thresholds for the staleness
//! predicate, and a configurable display formatter.
//!
//! "Today" is the machine's local calendar date, not UTC (see
//! `truth/tasks/2026-07/decide-whether-today-is-utc-or-local.typ`): a task filed at
//! 01:00 on the 29th carries the 29th, whatever the offset. Only
//! [`local_epoch_days`] knows about zones. Everything downstream is a plain
//! `YYYY-MM-DD` civil date with no offset attached, and every comparison is
//! date-to-date within that one calendar. A timestamp is `YYYY-MM-DDTHH:MM:SS`
//! on the same local clock: a file's modification time, and [`now_iso`], which
//! `now()` reads. Its date prefix still orders it against a date, and
//! [`date_part`] reads that prefix as a date.
//!
//! "Today" is pinnable for reproducible output (see
//! `truth/tasks/2026-07/pinnable-clock-for-reproducible-output.typ`).
//! [`crate::init_pinned_today`] (re-exported at the crate root, backed by
//! `crate::date::pin`) resolves `$MINDTAPE_NOW` once per process and caches the
//! result. `today_epoch_days`, below, is the single point every helper here
//! reads through, and no other function in this module touches the clock
//! directly.
//!
//! # Files
//!
//! - `pin.rs`: the env-driven override for "today", resolved once per process.

pub(crate) mod pin;

use chrono::Datelike as _;

/// Today's local date as `YYYY-MM-DD`.
#[must_use]
pub fn today_iso() -> String {
    let (year, month, day) = today_ymd();
    format!("{year:04}-{month:02}-{day:02}")
}

/// Today's local date as `(year, month, day)`.
#[must_use]
pub fn today_ymd() -> (i32, u8, u8) {
    epoch_days_to_ymd(today_epoch_days())
}

/// The current local instant as `YYYY-MM-DDTHH:MM:SS`, the form a `date-time`
/// field holds and a filter compares against `now()`.
///
/// The date comes from the same clock [`today_iso`] reads, so a pinned
/// `$MINDTAPE_NOW` still decides the day. A pin fixes the day alone, so the
/// time of day is midnight: a pinned run stays reproducible, and a `date`
/// field that truncates this instant still reads the pinned date.
#[must_use]
pub fn now_iso() -> String {
    if crate::date::pin::pinned_epoch_days().is_some() {
        return format!("{}T00:00:00", today_iso());
    }
    local_iso_datetime(&chrono::Local::now())
}

/// The date `count` days before today as `YYYY-MM-DD`.
#[must_use]
pub fn days_ago_iso(count: u64) -> String {
    let (year, month, day) = epoch_days_to_ymd(today_epoch_days().saturating_sub(count));
    format!("{year:04}-{month:02}-{day:02}")
}

/// The local timestamp of `time` as `YYYY-MM-DDTHH:MM:SS`, the form a filter
/// compares against `now()` and a timestamp literal. `None` before the Unix
/// epoch, where a task file's mtime has no meaning.
#[must_use]
pub fn iso_datetime_of(time: std::time::SystemTime) -> Option<String> {
    let at: chrono::DateTime<chrono::Local> = time.into();
    if at.timestamp() < 0 {
        return None;
    }
    Some(local_iso_datetime(&at))
}

/// The local timestamp of `at` in its own timezone, `YYYY-MM-DDTHH:MM:SS`.
/// Generic over the zone so a unit test can pin a fixed offset without
/// mutating `$TZ`.
fn local_iso_datetime<Tz: chrono::TimeZone>(at: &chrono::DateTime<Tz>) -> String {
    at.naive_local().format("%Y-%m-%dT%H:%M:%S").to_string()
}

/// The date part of an ISO date or timestamp: `2026-12-03` for both
/// `2026-12-03` and `2026-12-03T14:32:07`. `None` for a value that is neither,
/// so a caller can refuse it by name.
#[must_use]
pub fn date_part(value: &str) -> Option<String> {
    if let Ok(at) = value.parse::<jiff::civil::DateTime>() {
        return Some(at.date().to_string());
    }
    value
        .parse::<jiff::civil::Date>()
        .ok()
        .map(|date| date.to_string())
}

/// `value` as the one spelling a `date-time` field holds,
/// `YYYY-MM-DDTHH:MM:SS`. `None` for a bare date, a fractional second, a space
/// separator, or a time that doesn't exist.
///
/// `jiff` reads a wider grammar than this one format, so the parse alone is
/// not the check: the value must also be what the format writes back.
#[must_use]
pub fn parse_datetime(value: &str) -> Option<String> {
    let at: jiff::civil::DateTime = value.parse().ok()?;
    let text = at.strftime("%Y-%m-%dT%H:%M:%S").to_string();
    (text == value).then_some(text)
}

/// The local date or timestamp `spec` before the current instant, as a filter
/// compares it.
///
/// A span of calendar units (`days`, `weeks`, `months`, `years`) resolves to
/// the local date that many units before today, `YYYY-MM-DD`, so
/// `modified >= ago("1 day") && modified < now()` is yesterday. A span with a
/// clock unit (`hours`, `minutes`, `seconds`) resolves to the local timestamp
/// that long before the current instant, `YYYY-MM-DDTHH:MM:SS`, so
/// `modified >= ago("3 hours")` is the last three hours. `jiff` parses the span
/// and does the calendar arithmetic.
///
/// # Errors
/// Returns a message when `spec` is not a positive span `jiff` parses, or when
/// the subtraction leaves the representable range.
pub fn ago_iso(spec: &str) -> Result<String, String> {
    let today: jiff::civil::Date = today_iso()
        .parse()
        .map_err(|_| "today is not a date".to_owned())?;
    ago_iso_at(spec, today, &jiff::Zoned::now())
}

/// [`ago_iso`] against an injected today and current instant, so a unit test
/// can pin both.
fn ago_iso_at(spec: &str, today: jiff::civil::Date, now: &jiff::Zoned) -> Result<String, String> {
    let span: jiff::Span = spec.parse().map_err(|err| {
        format!("ago() takes a duration like \"1 day\" or \"3 hours\", not '{spec}': {err}")
    })?;
    if span.is_negative() {
        return Err(format!("ago() takes a positive duration, not '{spec}'"));
    }
    if has_clock_unit(&span) {
        let then = now
            .checked_sub(span)
            .map_err(|_| format!("ago() can't subtract '{spec}' from the current instant"))?;
        Ok(then.strftime("%Y-%m-%dT%H:%M:%S").to_string())
    } else {
        let then = today
            .checked_sub(span)
            .map_err(|_| format!("ago() can't subtract '{spec}' from today"))?;
        Ok(then.to_string())
    }
}

/// Whether `span` carries a clock unit, which makes `ago()` resolve to an
/// instant rather than a calendar date.
fn has_clock_unit(span: &jiff::Span) -> bool {
    span.get_hours() != 0
        || span.get_minutes() != 0
        || span.get_seconds() != 0
        || span.get_milliseconds() != 0
        || span.get_microseconds() != 0
        || span.get_nanoseconds() != 0
}

/// Today, as days since the Unix epoch: the process's pinned override if
/// [`crate::date::pin::init_pinned_today`] resolved one, else the system clock
/// read in the machine's local timezone. The only place in this module that
/// reads a clock.
fn today_epoch_days() -> u64 {
    if let Some(days) = crate::date::pin::pinned_epoch_days() {
        return days;
    }
    local_epoch_days(&chrono::Local::now())
}

/// Days since the Unix epoch for the calendar date `at` falls on *in its own
/// timezone*: the local date, not the UTC one, whenever `at` carries a local
/// offset.
///
/// Generic over the zone (rather than taking `DateTime<Local>`) so a unit test
/// can assert the offset-awareness against fixed offsets. Mutating `$TZ`
/// in-process is neither safe nor parallel-safe, and reading the real clock
/// twice (once inside the conversion, once outside) races a midnight rollover
/// between the two reads.
fn local_epoch_days<Tz: chrono::TimeZone>(at: &chrono::DateTime<Tz>) -> u64 {
    let date = at.date_naive();
    let month = u8::try_from(date.month()).unwrap_or(1);
    let day = u8::try_from(date.day()).unwrap_or(1);
    u64::try_from(days_from_civil(date.year(), month, day)).unwrap_or(0)
}

/// Parse a `YYYY-MM-DD` string into `(year, month, day)`. `None` if malformed.
#[must_use]
pub fn parse_ymd(date: &str) -> Option<(i32, u8, u8)> {
    let mut parts = date.split('-');
    let year: i32 = parts.next()?.parse().ok()?;
    let month: u8 = parts.next()?.parse().ok()?;
    let day: u8 = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((year, month, day))
}

/// One `{date:FMT}` token: the text that writes it, what the docs say it
/// expands to, and how it expands a `(year, month, day)`.
#[derive(Debug, Clone, Copy)]
pub struct DateToken {
    /// The token as written in a format string, such as `YYYY`.
    pub token: &'static str,
    /// A short description for the docs, such as `four-digit year`.
    pub expands_to: &'static str,
    expand: fn(i32, u8, u8) -> String,
}

impl DateToken {
    /// The token's text for `(year, month, day)`.
    #[must_use]
    pub fn render(&self, year: i32, month: u8, day: u8) -> String {
        (self.expand)(year, month, day)
    }
}

/// The tokens `format_iso` reads, longest first so that `MMMM` is not
/// consumed by `MM`. `format_iso` matches against this table and the docs
/// render it, so a token and its description cannot disagree.
pub const DATE_TOKENS: [DateToken; 8] = [
    DateToken {
        token: "YYYY",
        expands_to: "four-digit year",
        expand: |y, _, _| format!("{y:04}"),
    },
    DateToken {
        token: "YY",
        expands_to: "two-digit year (last two digits)",
        expand: |y, _, _| format!("{:02}", y.unsigned_abs() % 100),
    },
    DateToken {
        token: "MMMM",
        expands_to: "full month name (January to December)",
        expand: |_, m, _| month_name_full(m).to_owned(),
    },
    DateToken {
        token: "MMM",
        expands_to: "abbreviated month name (Jan to Dec)",
        expand: |_, m, _| month_name_abbr(m).to_owned(),
    },
    DateToken {
        token: "MM",
        expands_to: "zero-padded month (01 to 12)",
        expand: |_, m, _| format!("{m:02}"),
    },
    DateToken {
        token: "M",
        expands_to: "bare month (1 to 12)",
        expand: |_, m, _| m.to_string(),
    },
    DateToken {
        token: "DD",
        expands_to: "zero-padded day (01 to 31)",
        expand: |_, _, d| format!("{d:02}"),
    },
    DateToken {
        token: "D",
        expands_to: "bare day (1 to 31)",
        expand: |_, _, d| d.to_string(),
    },
];

/// Format a `YYYY-MM-DD` ISO date string using a display format template.
///
/// Tokens are the entries of [`DATE_TOKENS`], matched in table order.
/// Unrecognised characters pass through literally. Returns the input string
/// unchanged when it does not parse as `YYYY-MM-DD`.
#[must_use]
pub fn format_iso(iso: &str, fmt: &str) -> String {
    let Some((year, month, day)) = parse_ymd(iso) else {
        return iso.to_owned();
    };
    let mut out = String::with_capacity(fmt.len());
    let mut rest = fmt;
    while let Some(ch) = rest.chars().next() {
        if let Some((tok, tail)) = DATE_TOKENS
            .iter()
            .find_map(|t| rest.strip_prefix(t.token).map(|tail| (t, tail)))
        {
            out.push_str(&tok.render(year, month, day));
            rest = tail;
        } else {
            out.push(ch);
            rest = &rest[ch.len_utf8()..];
        }
    }
    out
}

const MONTH_NAMES_FULL: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

const MONTH_NAMES_ABBR: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

fn month_name_full(month: u8) -> &'static str {
    MONTH_NAMES_FULL
        .get(usize::from(month).saturating_sub(1))
        .copied()
        .unwrap_or("???")
}

fn month_name_abbr(month: u8) -> &'static str {
    MONTH_NAMES_ABBR
        .get(usize::from(month).saturating_sub(1))
        .copied()
        .unwrap_or("???")
}

/// Convert days since Unix epoch (1970-01-01) to Gregorian `(year, month, day)`.
///
/// Uses the civil calendar algorithm by Howard Hinnant, minus its
/// negative-`shifted` branch. `epoch_days` holds an unsigned value, so
/// `shifted` is at least `719_468` and the era division never needs the
/// round-towards-negative-infinity correction.
/// <https://howardhinnant.github.io/date_algorithms.html>
fn epoch_days_to_ymd(epoch_days: u64) -> (i32, u8, u8) {
    let shifted = i64::try_from(epoch_days).unwrap_or(0) + 719_468;
    let era = shifted / 146_097;
    let day_in_era = u64::try_from(shifted - era * 146_097).unwrap_or(0);
    let year_in_era =
        (day_in_era - day_in_era / 1460 + day_in_era / 36524 - day_in_era / 146_096) / 365;
    let base_year = i64::try_from(year_in_era).unwrap_or(0) + era * 400;
    let day_in_year = day_in_era - (365 * year_in_era + year_in_era / 4 - year_in_era / 100);
    let month_idx = (5 * day_in_year + 2) / 153;
    let day = u8::try_from(day_in_year - (153 * month_idx + 2) / 5 + 1).unwrap_or(1);
    let month = u8::try_from(if month_idx < 10 {
        month_idx + 3
    } else {
        month_idx - 9
    })
    .unwrap_or(1);
    let full_year = if u64::from(month) <= 2 {
        base_year + 1
    } else {
        base_year
    };
    (i32::try_from(full_year).unwrap_or(2000), month, day)
}

/// Convert Gregorian `(year, month, day)` to days since the Unix epoch
/// (1970-01-01). The inverse of [`epoch_days_to_ymd`] (same Howard Hinnant
/// civil calendar algorithm and source). Negative for a date before
/// 1970-01-01. [`crate::date::pin`] clamps that to epoch 0 rather than
/// wrapping, since nothing in this domain predates it.
pub(crate) fn days_from_civil(year: i32, month: u8, day: u8) -> i64 {
    let y = i64::from(year) - i64::from(month <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let year_of_era = u64::try_from(y - era * 400).unwrap_or(0); // [0, 399]
    let m = u64::from(month);
    let shifted_month = if m > 2 { m - 3 } else { m + 9 };
    let day_of_year = (153 * shifted_month + 2) / 5 + u64::from(day) - 1; // [0, 365]
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + i64::try_from(day_of_era).unwrap_or(0) - 719_468
}

#[cfg(test)]
mod tests;
