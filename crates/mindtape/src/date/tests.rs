#![allow(clippy::unwrap_used)]

use chrono::TimeZone as _;

use super::DATE_TOKENS;

use super::{
    ago_iso_at, date_part, days_ago_iso, days_from_civil, epoch_days_to_ymd, format_iso,
    iso_datetime_of, local_epoch_days, local_iso_datetime, now_iso, parse_datetime,
    today_epoch_days, today_iso, today_ymd,
};

/// 2026-07-28T22:00:00Z, the instant the deciding task records: still the 28th
/// in UTC, already the 29th three hours east.
fn late_july_evening_utc() -> chrono::DateTime<chrono::Utc> {
    chrono::Utc
        .with_ymd_and_hms(2026, 7, 28, 22, 0, 0)
        .single()
        .expect("22:00 UTC on 2026-07-28 is unambiguous")
}

/// The offset picks the calendar date, not the underlying instant: one moment,
/// read three hours east and five hours west, is two different days. This is
/// the assertion that pins "local, not UTC". Under the old UTC conversion both
/// sides would answer the 28th.
#[test]
fn local_epoch_days_reads_the_offsets_own_calendar_date() {
    let instant = late_july_evening_utc();
    let east = chrono::FixedOffset::east_opt(3 * 3600).expect("+03:00 is a valid offset");
    let west = chrono::FixedOffset::west_opt(5 * 3600).expect("-05:00 is a valid offset");

    assert_eq!(
        local_epoch_days(&instant.with_timezone(&east)),
        u64::try_from(days_from_civil(2026, 7, 29)).expect("after the epoch")
    );
    assert_eq!(
        local_epoch_days(&instant.with_timezone(&west)),
        u64::try_from(days_from_civil(2026, 7, 28)).expect("after the epoch")
    );
}

/// The timestamp reads the same offset-aware wall clock the date does: one
/// instant, three hours east and five hours west, is two different local
/// timestamps.
#[test]
fn local_iso_datetime_reads_the_offsets_own_wall_clock() {
    let instant = late_july_evening_utc();
    let east = chrono::FixedOffset::east_opt(3 * 3600).expect("+03:00 is a valid offset");
    let west = chrono::FixedOffset::west_opt(5 * 3600).expect("-05:00 is a valid offset");

    assert_eq!(
        local_iso_datetime(&instant.with_timezone(&east)),
        "2026-07-29T01:00:00"
    );
    assert_eq!(
        local_iso_datetime(&instant.with_timezone(&west)),
        "2026-07-28T17:00:00"
    );
}

/// A post-epoch instant formats as the 19-character `YYYY-MM-DDTHH:MM:SS`
/// shape a filter compares lexicographically.
#[test]
fn iso_datetime_of_formats_a_post_epoch_instant() {
    let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_787_000_000);
    let formatted = iso_datetime_of(time).expect("after the epoch");
    assert_eq!(formatted.len(), 19, "{formatted}");
    assert_eq!(&formatted[4..5], "-");
    assert_eq!(&formatted[10..11], "T");
}

/// A file mtime before 1970 has no meaning here. The field stays absent.
#[test]
fn iso_datetime_of_refuses_a_pre_epoch_instant() {
    let time = std::time::UNIX_EPOCH - std::time::Duration::from_secs(1);
    assert_eq!(iso_datetime_of(time), None);
}

/// A fixed local instant for the `ago()` tests: 2026-12-15T14:32:07Z.
fn fixed_now() -> jiff::Zoned {
    jiff::civil::date(2026, 12, 15)
        .at(14, 32, 7, 0)
        .in_tz("UTC")
        .expect("UTC is a valid zone")
}

/// A calendar-only span resolves to a date, so `ago("1 day")` is yesterday's
/// calendar day, not a rolling 24 hours.
#[test]
fn ago_reads_a_calendar_span_as_a_date() {
    let now = fixed_now();
    let today = now.date();
    assert_eq!(ago_iso_at("1 day", today, &now).unwrap(), "2026-12-14");
    assert_eq!(ago_iso_at("2 weeks", today, &now).unwrap(), "2026-12-01");
    assert_eq!(ago_iso_at("1 month", today, &now).unwrap(), "2026-11-15");
    assert_eq!(ago_iso_at("1 year", today, &now).unwrap(), "2025-12-15");
}

/// A span with a clock unit resolves to a timestamp, so `ago("3 hours")` is
/// the exact instant three hours back.
#[test]
fn ago_reads_a_clock_span_as_a_timestamp() {
    let now = fixed_now();
    let today = now.date();
    assert_eq!(
        ago_iso_at("3 hours", today, &now).unwrap(),
        "2026-12-15T11:32:07"
    );
    assert_eq!(
        ago_iso_at("90 minutes", today, &now).unwrap(),
        "2026-12-15T13:02:07"
    );
}

/// `ago()` is a look-back, so a negative span is a mistake rather than a
/// future date.
#[test]
fn ago_refuses_a_negative_span() {
    let now = fixed_now();
    assert!(ago_iso_at("-1 day", now.date(), &now).is_err());
}

/// A span `jiff` cannot parse names the input in the refusal.
#[test]
fn ago_refuses_a_span_it_cannot_parse() {
    let now = fixed_now();
    let err = ago_iso_at("soon", now.date(), &now).unwrap_err();
    assert!(err.contains("soon"), "{err}");
}

/// UTC is just the zero-offset case of the same conversion.
#[test]
fn local_epoch_days_at_utc_is_the_utc_date() {
    assert_eq!(
        local_epoch_days(&late_july_evening_utc()),
        u64::try_from(days_from_civil(2026, 7, 28)).expect("after the epoch")
    );
}

/// The clock fallback. This process has no `MINDTAPE_NOW` pin (the pin runs
/// out-of-process, see `date/pin_tests.rs` and
/// `crates/mindtape-cli/tests/it/date_pin_e2e.rs`), so `today_epoch_days` must
/// report the system clock. Bracketing it between two samples taken around the
/// call is rollover-safe: if midnight falls inside the window, the answer is
/// still one of the two ends.
#[test]
fn today_epoch_days_falls_back_to_the_system_clock() {
    let before = local_epoch_days(&chrono::Local::now());
    let days = today_epoch_days();
    let after = local_epoch_days(&chrono::Local::now());
    assert!(
        (before..=after).contains(&days),
        "today_epoch_days() = {days} outside the sampled window {before}..={after}"
    );
}

#[test]
fn epoch_zero_is_1970_01_01() {
    assert_eq!(epoch_days_to_ymd(0), (1970, 1, 1));
}

#[test]
fn known_date_2026_06_18() {
    // 2026-06-18 = day 20622 since Unix epoch
    assert_eq!(epoch_days_to_ymd(20_622), (2026, 6, 18));
}

#[test]
fn days_from_civil_is_the_inverse_of_epoch_days_to_ymd() {
    assert_eq!(days_from_civil(1970, 1, 1), 0);
    assert_eq!(days_from_civil(2026, 6, 18), 20_622);
}

#[test]
fn days_from_civil_before_epoch_is_negative() {
    assert!(days_from_civil(1969, 12, 31) < 0);
}

#[test]
fn today_iso_looks_like_a_date() {
    let date = today_iso();
    let parts: Vec<&str> = date.split('-').collect();
    assert_eq!(parts.len(), 3);
    assert_eq!(date.len(), 10);
}

/// `now()` is a timestamp on the same clock `today_iso` reads, so its date
/// part is today and its time part is a real time of day.
#[test]
fn now_iso_is_today_as_a_timestamp() {
    let now = now_iso();
    assert_eq!(now.len(), 19, "{now}");
    assert_eq!(parse_datetime(&now), Some(now.clone()));
    assert_eq!(date_part(&now), Some(today_iso()));
}

/// A `date-time` is the one spelling, `YYYY-MM-DDTHH:MM:SS`. `jiff` reads a
/// wider grammar, so a bare date, a missing second, a fraction and a space
/// separator are all refused.
#[test]
fn parse_datetime_reads_only_the_one_spelling() {
    assert_eq!(
        parse_datetime("2026-12-09T08:00:00"),
        Some("2026-12-09T08:00:00".to_owned())
    );
    for text in [
        "2026-12-09",
        "2026-12-09T08:00",
        "2026-12-09T08:00:00.5",
        "2026-12-09 08:00:00",
        "2026-12-09T08:00:00Z",
        "soon",
    ] {
        assert_eq!(parse_datetime(text), None, "{text}");
    }
}

#[test]
fn today_ymd_roundtrips_to_iso() {
    let (year, month, day) = today_ymd();
    let iso = format!("{year:04}-{month:02}-{day:02}");
    assert_eq!(iso, today_iso());
}

#[test]
fn days_ago_iso_is_before_today() {
    let ago = days_ago_iso(1);
    let today = today_iso();
    assert!(ago < today, "{ago} should be before {today}");
}

#[test]
fn days_ago_iso_zero_equals_today() {
    assert_eq!(days_ago_iso(0), today_iso());
}

#[test]
fn days_ago_saturates_at_epoch() {
    // Far in the past: should not panic
    let _ = days_ago_iso(u64::MAX);
}

#[test]
fn every_token_in_the_table_is_read_by_format_iso() {
    for t in DATE_TOKENS {
        let out = format_iso("2026-03-07", t.token);
        assert_ne!(out, t.token, "{} passed through literally", t.token);
        assert_eq!(out, t.render(2026, 3, 7));
    }
}

#[test]
fn tokens_are_ordered_longest_first() {
    for (i, a) in DATE_TOKENS.iter().enumerate() {
        for b in DATE_TOKENS.iter().skip(i + 1) {
            assert!(
                !b.token.starts_with(a.token) || a.token == b.token,
                "{} shadows {}",
                a.token,
                b.token
            );
        }
    }
}

#[test]
fn format_iso_default_reproduces_iso() {
    assert_eq!(format_iso("2026-06-27", "YYYY-MM-DD"), "2026-06-27");
}

#[test]
fn format_iso_reordered_dd_mm_yyyy() {
    assert_eq!(format_iso("2026-06-27", "DD.MM.YYYY"), "27.06.2026");
}

#[test]
fn format_iso_abbreviated_month() {
    assert_eq!(format_iso("2026-06-27", "DD MMM YYYY"), "27 Jun 2026");
}

#[test]
fn format_iso_full_month_name() {
    assert_eq!(format_iso("2026-06-27", "MMMM DD, YYYY"), "June 27, 2026");
}

#[test]
fn format_iso_two_digit_year() {
    assert_eq!(format_iso("2026-06-27", "DD/MM/YY"), "27/06/26");
}

#[test]
fn format_iso_bare_month_and_day() {
    assert_eq!(format_iso("2026-06-07", "M/D/YYYY"), "6/7/2026");
}

#[test]
fn format_iso_invalid_input_passes_through() {
    assert_eq!(format_iso("not-a-date", "DD.MM.YYYY"), "not-a-date");
}

#[test]
fn format_iso_mmmm_not_eaten_by_mm() {
    // MMMM must match before MM
    assert_eq!(format_iso("2026-01-15", "MMMM"), "January");
}

#[test]
fn epoch_days_to_ymd_last_day_of_era() {
    // day_in_era = 146096 exercises -day_in_era/146096 (col 62 -/+)
    // and month_idx = 11 (col 173 - vs /).
    assert_eq!(epoch_days_to_ymd(11_016), (2000, 2, 29));
}

#[test]
fn epoch_days_to_ymd_era_boundary_operators() {
    // day_in_era = 36524 exercises +day_in_era/36524 (col 41 +/- and +/*)
    // and -day_in_era/146096 rewritten as / (col 62 - vs /) — the
    // mutated operator changes year_in_era from 100 to 99.
    assert_eq!(epoch_days_to_ymd(47_541), (2100, 3, 1));
}

#[test]
fn days_from_civil_before_year_1() {
    // Exercises the y < 0 branch in era calculation (col 191 - vs +, - vs /).
    assert_eq!(days_from_civil(0, 1, 1), -719_528);
}

#[test]
fn days_from_civil_february() {
    // Month = 2 exercises the m > 2 vs m >= 2 boundary (col 194).
    // The >= mutant misroutes month=2 into the m - 3 arm, producing
    // u64 underflow (panic or wrapped garbage).
    assert_eq!(days_from_civil(1970, 2, 1), 31);
}

/// A date is its own date part, a timestamp truncates to its date, and
/// anything else has none.
#[test]
fn date_part_reads_a_date_or_a_timestamp() {
    for (value, expected) in [
        ("2026-12-03", Some("2026-12-03")),
        ("2026-12-03T14:32:07", Some("2026-12-03")),
        ("2026-12-03T00:00:00", Some("2026-12-03")),
        ("wip", None),
        ("2026-13-03", None),
        ("", None),
    ] {
        assert_eq!(date_part(value).as_deref(), expected, "{value}");
    }
}
