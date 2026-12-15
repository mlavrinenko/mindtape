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

const VIEW_CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\n[views.modified-today]\nfilter = 'terminal and modified >= now()'\n";

const TASK: &str = mindtape::typst_task!(
    "(\n  \
title: \"Close the parser gap\",\n  \
status: done(2026, 12, 15),\n\
)\n\n== Body\n"
);

/// The ids `filter` selects in a project whose one task file carries the mtime
/// 2026-12-15T14:32:07Z, with `now` pinned.
#[cfg(unix)]
fn ids_in(config: &str, filter: &str, now: &str) -> Vec<String> {
    let dir = support::scaffold_config(config, &[("close-the-parser-gap.typ", TASK)]);
    stamp(dir.path());
    support::ls_ids(dir.path(), filter, &[("TZ", "UTC"), ("MINDTAPE_NOW", now)])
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
    assert_eq!(
        ids_in(CONFIG, "terminal and modified >= now()", "2026-12-15"),
        ["close-the-parser-gap"]
    );
}

/// `modified < now()` is before today, so the next day's pin matches.
#[cfg(unix)]
#[test]
fn modified_is_before_now_after_the_day() {
    assert_eq!(
        ids_in(CONFIG, "terminal and modified < now()", "2026-12-16"),
        ["close-the-parser-gap"]
    );
}

/// `ago("1 day")` is yesterday, so the same file is yesterday's close.
#[cfg(unix)]
#[test]
fn ago_selects_yesterday() {
    assert_eq!(
        ids_in(
            CONFIG,
            "terminal and modified >= ago(\"1 day\") and modified < now()",
            "2026-12-16"
        ),
        ["close-the-parser-gap"]
    );
}

/// `mt ls @modified-today` resolves the mtime view.
#[cfg(unix)]
#[test]
fn modified_today_view_selects_todays_change() {
    assert_eq!(
        ids_in(VIEW_CONFIG, "@modified-today", "2026-12-15"),
        ["close-the-parser-gap"]
    );
}
