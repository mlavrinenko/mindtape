#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Let a derived field be a column",
  x-kind: "feat",
  priority: ice(
    impact: 4,
    confidence: 0.9,
    ease: 6,
  ),
  x-difficulty: 3,
  tags: ("mt", "cli", "stateless"),
  x-assignee: "agent",
  status: proposed(2026, 12, 6),
)

== AS-IS

A derived field filters and sorts, but `--columns` refuses it.

+ 🔴 `crates/mindtape/src/config/ls.rs:63` `is_column` accepts `LS_COLUMNS` or a declared `x-` field, never `derived.<name>`.
+ 🔴 `mt ls --columns derived.score` prints `error: unknown column: 'derived.score'`.

```
$ mt ls --columns derived.score
error: unknown column: 'derived.score'
hint: columns are slug#, status, ready, priority, due, x-assignee, title, why, children, progress, file, x-assignee, x-difficulty, x-kind
```

== TO-BE

- 🟢 `--columns derived.<name>` renders a scalar derived field.
- 🟢 The vocabulary refuses a record or a list of records, as it refuses a declared record.
- 🟢 `[ls.columns."derived.<name>"]` carries a `label` and a `when`.
- 🟢 The cell renders by the collector's `returns` type: a number as digits, a date through `[ls] date-format`, a list joined.
- 🟢 `--json` and CSV carry the same value.
- 🟢 A missing value is blank.
- 🟢 The unknown-column hint lists each column once.

```
$ mt ls --columns title,derived.score
TITLE  SCORE
A      6
```

== Changes

- `crates/mindtape/src/config/ls.rs`: `is_column` accepts a scalar derived field, and `column_type` resolves its `returns`.
- `crates/mindtape/src/config/ls_columns.rs`: the label rule, the unknown-column hint, and one entry per column in the hint.
- `crates/mindtape-cli/src/render/columns.rs`: the `derived.` arm.
- `crates/mindtape-cli/src/render/extra.rs`: the derived cell, or a sibling module.
- `crates/mindtape/src/config/ls_tests.rs`, `crates/mindtape-cli/src/cmd/ls/tests.rs`: the tests.
- `schema/config.schema.json`: regenerate.

== Alternatives

- A `[ls.columns]` entry alone: the vocabulary refuses a name the config doesn't declare, and a column needs a type to render.
- A `derived` prefix in `LS_COLUMNS`: the collector names are the project's, so the vocabulary cannot list them.

== Out of scope

- A display rule on a derived field. `let-a-collector-carry-a-display` carries it.
- A derived record's leaf as a column. The vocabulary refuses the root, as it refuses a declared record.

== Dogfood

A collector's value is the one field a project computes rather than authors. Showing it in the table is what makes a formula column useful.

== Goals

+ #Helps(adopter, to: read-tasks-at-a-glance)[a computed value shows in the table].
+ #Helps(adopter, to: adopt-in-one-line)[a collector's value is a column without a core field].
+ #Neutral(guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
