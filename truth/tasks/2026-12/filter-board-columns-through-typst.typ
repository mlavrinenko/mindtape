#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Filter board columns through Typst",
  x-kind: "refactor",
  x-priority: (
    impact: 3,
    confidence: 0.95,
    ease: 8,
  ),
  x-difficulty: 2,
  tags: ("mt", "stateless"),
  x-assignee: "agent",
  status: done(2026, 12, 14),
  links: depends-on(
    "swap-every-filter-to-the-typst-record.typ",
  ),
)
== AS-IS

The board builds an `evalexpr` tree inline, with no typed wrapper.

+ Run `mt at <name>`. A column's `filter` and `top` parse into a tree whose fields are the other columns' cells.
+ Run `mt at`. `hide = "open == 0"` reads a cell count.
+ 🔴 The board is the only surface with no parse error of its own. A typo surfaces from a shared helper.

== TO-BE

- 🟢 A column's `filter` and `top` are Typst over the project's tasks, the same `task` and `tasks` record every filter reads.
- 🟢 `hide` is Typst over the cells, each column name bound to its count or its top task.
- 🟢 The board's 22 tests are rewritten, and a bad expression carries the column key and its line.

```toml
[[board.columns]]
name = "open"
filter = 'not terminal'
top = 'not terminal and priority >= 7'
```

== Changes

- `crates/mindtape/src/at/board.rs`: a column's `filter`, `top` and `fallback` parse at board load into the shared `Filter` query. `hide` compiles once into a `Compiled` query with one parameter per column whose name is one plain Typst identifier. A probe with representative placeholder cells rejects runtime errors and non-bool answers at load.
- `crates/mindtape/src/collect/formula_scan.rs` and `crates/mindtape/src/collect/mod.rs`: the free-name scan gains a `hide` mode that skips fields, methods, named keys and local bindings while reading a bare callee. `hide` uses it so a failed column named like a method is not read.
- `crates/mindtape/src/at/board_tests.rs` and `crates/mindtape/src/at/board_hide_tests.rs`: 39 board tests use Typst, including regressions for non-identifier column names, method and field names, failed-cell reads, placeholder-only runtime failures, fallback parse errors and status precedence.
- `crates/mindtape/src/filter/expr.rs`: stale comments drop the claim that `connective` and the old-language helpers serve conditions.
- `schema/at.schema.json` and `www/utils/cli-notes.typ`: `hide` docs state the Typst surface, with counts as numbers, top cells as titles, an empty top as `""`, only single-identifier column names bound, and failed-cell reads visible.
- `crates/mindtape/src/at/board.toml`: already carried the approved Typst spelling (`not terminal`, `ready`, `blocked`, `open == 0`), with no edit needed.
- `www/content/read-many-projects.typ`: the board's built-in columns read `not terminal`.
- As built, a column's syntax error fails `at.toml` load with its column key and line/column. A name unknown to one project fails that cell with the same column key and location. `hide` binds only a single-identifier column name. A count reads as a number, a top as its task title, and an empty top as `""`. A failed cell a free read names leaves the row visible. Load rejects `hide` syntax, assignments, unknown names and a non-bool answer. Load probes `hide` with a count of `1` and a top title of `task title`, so input-independent runtime errors fail load. A second empty probe still catches an unknown name a short-circuited branch hides. An empty top still keeps the row visible at runtime.


== Out of scope

- The board renderer and the `[at]` layering.
- Cross-project tasks: a column still reads its own project's set.

== Dogfood

This repo's board columns are the fixture, and `mt at` is the command that shows them.

== Goals

+ #Helps(adopter, to: keep-the-engine-agnostic)[because the last surface with its own vocabulary joins the same record].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
