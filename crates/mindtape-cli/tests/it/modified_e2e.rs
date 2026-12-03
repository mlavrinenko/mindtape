//! End-to-end coverage for the `modified` filter field: the task file's
//! modification time as a local timestamp, compared against `now()` and
//! `ago()`.
//!
//! A fixed mtime and `TZ=UTC` make the timestamp the same on every machine.
//! `MINDTAPE_NOW` pins the date `now()` and `ago()` read.
#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use std::path::Path;
use std::time::{Duration, SystemTime};

use crate::support;

const CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n";

const VIEW_CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\n[views.closed-today]\nfilter = 'terminal && modified >= now()'\n";

const TASK: &str = mindtape::typst_task!(
    "(\n  \
title: \"Close the parser gap\",\n  \
status: done(2026, 12, 15),\n\
)\n\n== Body\n"
);

fn scaffold() -> tempfile::TempDir {
    support::scaffold_config(CONFIG, &[("close-the-parser-gap.typ", TASK)])
}

/// Set the task file's mtime to 2026-12-15T14:32:07Z.
#[cfg(unix)]
fn stamp(dir: &Path) {
    let file = dir.join("tasks/close-the-parser-gap.typ");
    let handle = std::fs::File::options().write(true).open(&file).unwrap();
    let at = SystemTime::UNIX_EPOCH + Duration::from_secs(1_797_345_127);
    handle.set_modified(at).unwrap();
}

/// `modified >= now()` is today, whatever the time of day.
#[cfg(unix)]
#[test]
fn modified_is_today_against_now() {
    let dir = scaffold();
    stamp(dir.path());
    let ids = support::ls_ids(
        dir.path(),
        "terminal && modified >= now()",
        &[("TZ", "UTC"), ("MINDTAPE_NOW", "2026-12-15")],
    );
    assert_eq!(ids, ["close-the-parser-gap"]);
}

/// `modified < now()` is before today, so the next day's pin matches.
#[cfg(unix)]
#[test]
fn modified_is_before_now_after_the_day() {
    let dir = scaffold();
    stamp(dir.path());
    let ids = support::ls_ids(
        dir.path(),
        "terminal && modified < now()",
        &[("TZ", "UTC"), ("MINDTAPE_NOW", "2026-12-16")],
    );
    assert_eq!(ids, ["close-the-parser-gap"]);
}

/// `ago("1 day")` is yesterday, so the same file is yesterday's close.
#[cfg(unix)]
#[test]
fn ago_selects_yesterday() {
    let dir = scaffold();
    stamp(dir.path());
    let ids = support::ls_ids(
        dir.path(),
        "terminal && modified >= ago(\"1 day\") && modified < now()",
        &[("TZ", "UTC"), ("MINDTAPE_NOW", "2026-12-16")],
    );
    assert_eq!(ids, ["close-the-parser-gap"]);
}

/// `mt ls @closed-today` resolves the view the request asked for.
#[cfg(unix)]
#[test]
fn closed_today_view_selects_todays_close() {
    let dir = support::scaffold_config(VIEW_CONFIG, &[("close-the-parser-gap.typ", TASK)]);
    stamp(dir.path());
    let ids = support::ls_ids(
        dir.path(),
        "@closed-today",
        &[("TZ", "UTC"), ("MINDTAPE_NOW", "2026-12-15")],
    );
    assert_eq!(ids, ["close-the-parser-gap"]);
}
