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
  status: proposed(2026, 12, 11),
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

- `crates/mindtape/src/at/board.rs`: the inline tree becomes a compiled query of the task record and of the cell record.
- `crates/mindtape/src/at/board_tests.rs`: 22 expressions rewritten.
- `crates/mindtape/src/at/board.toml`: the built-in columns in Typst. Its `ready` and `blocked` filters keep working, since the swap binds both.


== Out of scope

- The board renderer and the `[at]` layering.
- Cross-project tasks: a column still reads its own project's set.

== Dogfood

This repo's board columns are the fixture, and `mt at` is the command that shows them.

== Goals

+ #Helps(adopter, to: keep-the-engine-agnostic)[because the last surface with its own vocabulary joins the same record].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
