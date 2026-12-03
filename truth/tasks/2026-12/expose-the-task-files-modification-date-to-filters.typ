#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Expose the task file's modification time to filters",
  x-kind: "feat",
  priority: ice(
    impact: 6,
    confidence: 0.9,
    ease: 7,
  ),
  difficulty: 3,
  tags: ("mt", "stateless"),
  assignee: "agent",
  status: done(2026, 12, 3),
)

== AS-IS

A filter cannot read when a task file last changed, so `closed-today` has no field to compare with `now()`.

+ Run `mt ls 'modified >= now()'` in a project.
+ 🔴 It prints `error: unknown field: 'modified' in filter 'modified >= now()'`.
+ Run `mt ls 'terminal && status.date == now()'` and it lists the tasks closed today, but that reads the authored status date, not the file's own history.

== TO-BE

- 🟢 `modified` is the task file's modification time, `YYYY-MM-DDTHH:MM:SS` on the local clock, the same calendar `now()` reads.
- 🟢 `modified >= now()` is today, `modified < now()` before today, and `miss(modified)` a task with no file on disk.
- 🟢 `ago("1 day")` is yesterday's date, so `modified >= ago("1 day") && modified < now()` is yesterday. `ago("1 month")` and `ago("1 year")` are dates too, and `ago("3 hours")` is a timestamp. `jiff` parses the span.
- 🟢 `--sort modified` orders by the time, because the field registry gives filter and sort together.
- 🟢 A warm load reads the file's current mtime, not the cached one.
- 🟢 A task read from a commit state has no `modified`: a git blob carries no mtime.

```
$ mt ls 'terminal && modified >= now()'
SLUG#  STATUS  TITLE                 FILE
a1b    done    Close the parser gap  truth/tasks/2026-12/close-the-parser-gap.typ
```

== Changes

- `crates/mindtape/src/model/fields_tests.rs`: the red test first, `modified` is `Missing` on a bare task.
- `crates/mindtape/src/filter/modified_tests.rs`: `modified >= now()` matches today, `modified < now()` before today, and `ago("1 day")` yesterday.
- `crates/mindtape/src/loader/tests_cache.rs`: a warm hit carries the file's current mtime, not the cached one.
- `crates/mindtape-cli/tests/it/`: the end-to-end test, `mt ls 'modified >= now()'` with a pinned `TZ` and a fixed mtime, `cfg(unix)`.
- `crates/mindtape/src/model/mod.rs`: `Task::modified: Option<String>`, `None` in `from_marker`.
- `crates/mindtape/src/date/mod.rs`: `iso_datetime_of(SystemTime) -> Option<String>` and `ago_iso(&str) -> Result<String, String>`, the local timestamp and the `jiff` span subtraction. A calendar-only span returns a date, a clock span a timestamp. Add `jiff` to `crates/mindtape/Cargo.toml`. It is already in the tree transitively.
- `crates/mindtape/src/loader/mod.rs`: `stamp_modified` in `assemble.rs` stats the file and sets the field in `replay` and `record_miss`, so a warm hit and a cold eval agree. `task_at` leaves it `None`.
- `crates/mindtape/src/model/fields.rs`: the `modified` `FieldDef`, so filter and sort both read it. The matching note in `www/utils/filter-field-notes.typ` and the `ago()` sentence in `www/content/filters.typ`.
- `crates/mindtape/src/filter/expr.rs`: `resolve_now_or_literal` accepts `ago("...")` and returns the date or timestamp.

== Alternatives

- `modified` (recommended): the POSIX word for a file's mtime, and the one a reader guesses.
- `mtime`: precise to a programmer, opaque to everyone else.
- `file-modified`: `file` is the display column, not a field, and a filter that names it fails.
- `touched`: collides with `touches()`, which reads git history.
- `status.date == now()`: already answers the example for a task closed through `mt`. It reads the authored close date, not the file's history, so it misses a hand-edited close and an edit after closing.
- `modified == now()`: a timestamp equality is a one-second window. The view uses `>=` against the date.
- `days_ago(N)`: one function per unit, and a new one for every month, year or hour. `ago("1 month")` reads one interval.

== Out of scope

- A `modified` column in `mt ls`. `[ls] columns` is a separate vocabulary, and the field is a filter first.
- `mt ls --json`. The canonical schema stays as it is, so no schema version bump.
- A config knob for the timezone. `TZ` already covers the override, and the local clock is the one `now()` reads.

== Dogfood

The request's `mt ls @closed-today` is `[views.closed-today]` with `filter = 'terminal && modified >= now()'`, and `@closed-yesterday` is `terminal && modified >= ago("1 day") && modified < now()`. This repo's `.mindtape/config.toml` declares both. On this repo's 1,200-task backlog, a warm `mt ls @closed-today` reads each file's mtime without a cold eval.

== Goals

+ #Helps(adopter, to: keep-plain-files)[the timestamp comes from the file itself. The view reads it without an index or a database].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
