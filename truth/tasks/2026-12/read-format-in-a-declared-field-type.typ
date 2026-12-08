#import "/truth/prelude/2/lib.typ": *

#let impact = 6
#let confidence = 0.9
#let ease = 4

#show: task.with(
  title: "Read `format` in a declared field type",
  x-kind: "feat",
  x-priority: (impact: impact, confidence: confidence, ease: ease),
  x-difficulty: 2,
  tags: ("mt", "cli", "stateful"),
  x-assignee: "agent",
  status: proposed(2026, 12, 8),
)

== AS-IS

A declared field's `format` accepts only `path` and `date`, so a timestamp has no declared type.

+ Declare a leaf as `{ type = "string", format = "date-time" }` and run `mt ls`.
+ 🔴 It refuses the config:

```
$ mt ls
error: .mindtape/config.toml:9:8: can't parse config: #/properties/at/format: `date-time` is not supported yet
```

+ Declare the leaf `"string"` and write `at: "2026-12-09T08:00:00"` instead.
+ 🔴 It compares as text, so `x-reviewed.at < now()` is false for a review at 08:00 on the day `now()` reads: `"2026-12-09T08:00:00" > "2026-12-09"`.


== TO-BE

- 🟢 `format` is a first-class keyword on a scalar shape, not two hardcoded atoms.
- 🟢 `{ type = "string", format = "date-time" }` is a timestamp: `YYYY-MM-DDTHH:MM:SS`, validated at load, compared and sorted as an instant.
- 🟢 `now()` returns the current instant, so `x-reviewed.at < now()` is true for a review at 08:00 on the day `now()` reads.
- 🟢 A `date` field truncates a `date-time` literal to its date, so `x-due <= now()` still holds on the due day and `x-due < now()` still means overdue.
- 🟢 A `date-time` field reads a `date` literal as its start of day.
- 🟢 `mt` refuses a format it doesn't read by name, and lists the ones it does.

```toml
[tasks.fields.x-reviewed]
type = { type = "object", properties = { at = { type = "string", format = "date-time" }, note = "string" } }
```


== Changes

- `crates/mindtape/src/config/value_type/tests.rs`: the red test first, a `date-time` atom accepting a timestamp and refusing a bare date.
- `crates/mindtape/src/config/value_type/atoms.rs`: add `Atom::DateTime`, with its `accepts`, `parse_text`, `as_str`, `type_name` and `format`.
- `crates/mindtape/src/config/value_type/parse.rs`: `atom_kind` reads `("string", Some("date-time"))`.
- `crates/mindtape/src/config/value_type/refusals.rs`: `unknown_format` lists the formats `mt` reads.
- `crates/mindtape/src/date/mod.rs`: `now_iso()` returns `YYYY-MM-DDTHH:MM:SS` from the clock `today_iso` already reads.
- `crates/mindtape/src/filter/compare.rs`: a `date` field truncates a `date-time` literal, and a `date-time` field reads a `date` literal as its start of day.
- `crates/mindtape/src/filter/expr.rs`: `now()` returns `now_iso()`, still a string, since `resolve_now_or_literal` returns one and `HVal` is upstream.
- `schema/config.schema.json`: regenerate with `mt schema --write`.
- `CHANGELOG.md`: one `[Unreleased] / Added` entry.


== Rollback

Revert the commit. `format = "date-time"` becomes an unknown format again, and a config that wrote it fails to load. `now()` returns `YYYY-MM-DD` again. A task file doesn't change.


== Alternatives

- `datetime`, the Typst spelling: a second name for one format, and the config would spell a Typst type rather than a JSON Schema one.
- `timestamp`: names the unit, not the shape, and a date is a timestamp too.
- A `datetime` atom on the harvest side: `typst-world`'s `format_date` drops the time before `mt` sees the value, so it is an upstream change, not this one.
- Truncating a `date-time` to its date when compared with a `date`: `x-reviewed.at < now()` stays false for a review today, which is the case this task exists for.


== Out of scope

- The harvest. `typst-world`'s `format_date` drops the time of day, so a `datetime(...)` in a task file still reads as a date. That is an upstream change. This task makes the string spelling first-class.
- Other formats (`email`, `uuid`, `uri`, `time`, `duration`) until a project needs one. Each is one `Atom` and one `atom_kind` arm.
- A timezone. A `date-time` is local time with no offset, as Typst's `datetime` is.


== Dogfood

Not applicable: this repo's backlog doesn't record a timestamp. A project that records a review time gets a declared type for it instead of a string.


== Goals

+ #Helps(adopter, to: beat-markdown)[a timestamp reaches a rule as a value of its declared type, not as text a rule re-parses].
+ #Helps(adopter, to: explain-itself)[`mt` refuses a format it doesn't read by name, and lists the ones it does].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, keep-plain-files, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).

