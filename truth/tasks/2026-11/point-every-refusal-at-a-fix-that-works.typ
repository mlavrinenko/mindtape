#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Point every refusal at a fix that works",
  kind: "fix",
  priority: ice(
    impact: 3,
    confidence: 0.9,
    ease: 8,
  ),
  difficulty: 1,
  tags: ("mt", "cli", "tooling", "stateless"),
  assignee: "agent",
  status: proposed(2026, 11, 29),
)

== AS-IS

Two messages point at a fix that fails.

+ Declare `[tasks.fields.x-ship] type = ["date"]`.
+ Run `mt ls --columns estimate.foo`.
+ 🔴 It says `declare [tasks.fields.estimate] first`, and declaring it fails: `configured in [tasks.estimate], not here`.
+ 🔴 `mt set --help` says `x-ship (as a list)`, and `mt set <task> x-ship=2026-5-5,2026-6-6` fails as a date.

```console
$ mt ls --columns estimate.foo
error: unknown column: 'estimate.foo'
hint: declare [tasks.fields.estimate] first
$ mt set --help
… `x-ship` (as a list) …
$ mt set 596 x-ship=2026-5-5,2026-6-6
error: a YYYY-MM-DD date is expected: '2026-5-5,2026-6-6' for field 'x-ship'
```

== Environment

- `main` at 65690ce6, `mt` built with `just build-mt`, on Linux.
- A scratch project declaring `[tasks.fields.x-ship] type = ["date"]`.

== TO-BE

- 🟢 A dotted path on a core field's root says the field is not a column, not that a table is missing.
- 🟢 `mt set --help` says what a list field's items are. A reader knows to pass one at a time or use `+=`.

```
$ mt ls --columns estimate.foo
error: unknown column: 'estimate.foo'
hint: columns are slug#, status, ready, priority, due, assignee, title, why, children, progress, file
$ mt set --help
… `x-ship` (as a YYYY-MM-DD date, one at a time) …
```

== Changes

- `crates/mindtape/src/config/ls_columns.rs`: `unknown_column`'s undeclared-root hint fires only for an `x-` root, so a core field's root gets the column enumeration instead of a table that cannot exist.
- `crates/mindtape-cli/src/cmd/set.rs`: the list annotation states the element type, so a `["date"]` field reads `(as a YYYY-MM-DD date, one at a time)` and a `["string"]` field keeps `(as a list)`.

== Out of scope

- A comma-separated list on `mt set`. One item at a time and `+=` are the grammar today.
- A column for a core field with no `LS_COLUMNS` entry (`kind`, `estimate`, `tags`). Each is its own task.
- The `choices` array a slot splices. `render-a-slots-choices-through-typ-array.typ` owns it.

== Dogfood

Not applicable: this repo doesn't declare an `x-` field of a list type and doesn't read a core field as a column. The first adopter is a project that types a dotted column by hand and reads the help for a list field.

== Goals

+ #Helps(adopter, to: explain-itself)[a hint points at a command or a key that works. A second refusal never follows the first].
+ #Helps(adopter, to: run-checks-at-the-write)[the help says what a list field's items are. The first write lands].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, match-docs-to-code).
