#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Rewrite the condition and commit docs for Typst",
  x-kind: "docs",
  x-priority: (
    impact: 4,
    confidence: 0.95,
    ease: 6,
  ),
  x-difficulty: 3,
  tags: ("mt", "stateless"),
  x-assignee: "agent",
  status: done(2026, 12, 14),
  links: depends-on(
    "run-the-ls-conditions-on-typst.typ",
    "read-a-commit-as-a-typst-record.typ",
  ),
)
== AS-IS

The conditions and commit-rule pages document a language the binary does not speak.

+ Read `www/content/conditions.typ`. It lists 11 functions and defers operators to `/filters/`.
+ Read `www/content/commit-rules.typ` and `commit-rules/scope.typ`. Both spell `has(refs)` and `matches(subject, …)`.
+ 🔴 `just docs::facts` requires a note per condition function, and the file still lists them.

== TO-BE

- 🟢 The pages describe the ambient record and the commit record, with the same operators the filters page describes.
- 🟢 Every capture is re-recorded from the binary. A stale example fails the build.
- 🟢 Delete `www/utils/condition-function-notes.typ` and the requirement it feeds.

== Source of truth

`crates/mindtape/src/filter/condition.rs` for the ambient names and `crates/mindtape/src/commit/expr.rs` for the commit record.

== Changes

- `www/content/conditions.typ`: the ambient record table (`branch`, `tty`, `stdin-tty`, `today`, `format`, `env`, `column` with `empty`, `contested`, `named` and `blocked`), `on_branch("glob")` as a prelude function, and Typst operators and methods. The page doesn't read a generated function table.
- `www/content/commit-rules.typ` and `www/content/commit-rules/scope.typ`: the commit fields (`subject`, `refs`, `files`, `trailers`, `tasks-only`, `in-range`, `is-merge`), task-scope fields (`named`, `retires-other`, `records-other`), state wrappers (`head(...)`, `staged(...)`, `worktree(...)` with `exists`), `into("done")`, `count_paths(files, ...)`, and Typst operators. `when` and `assert` examples use `status.name`, `.any(...)`, `contains(regex(...))` and `len()`.
- `www/content/hooks.typ`, `www/content/hooks/add.typ`, `www/content/templates/filling.typ` and `www/content/columns/stem-hash.typ`: hook and condition examples use the ambient record and status dictionaries.
- `www/utils/condition-function-notes.typ`: deleted. `www/generate-facts.sh` drops the `condition-functions.json` feed.
- Capture scripts: the config slices already carry the new syntax, and `just docs::gen` records every capture from the binary. `target/debug/mt schema --write` leaves `schema/` unchanged.
- `crates/mindtape/src/filter/condition_names.rs`, `crates/mindtape/src/collect/formula_scan.rs`, `expr/compiled.rs`, `filter/condition.rs` and `filter/condition_env.rs`: the validator walks the Typst syntax in scope. Closure parameters, `let` and `for` bindings bind locally, and standard Typst globals compile. A task field root still fails even when a global shares the name (`path`, `start`, `title`). Nearest hints stay within the ambient and common-standard vocabulary.
- `crates/mindtape/src/filter/condition_globals_tests.rs`: covers the closure and loop bindings, `lower` and `regex` conditions, every default record root refused in live and dead branches, `column` key checks and the hints. `condition_tests.rs` keeps the existing condition coverage.
- As built: the conditions page says `column.empty` is `true` in an `[[ls.rules]]` condition and the other three column facts are `false`. The scope page says `retires-other` reads the head state (`HEAD`, `HEAD^` under amend, or the parent in a range check) and counts a rename. The stem-hash page gives the `file` column's built-in `when`. The conditions page describes the ambient record by hand and doesn't keep a saved vocabulary list. The commit-rules and scope tables use the hyphenated field spellings. Unrelated recipe pages that still spell `!terminal` or `count(...)` stay for `delete-evalexpr`.

== Out of scope

- The filters page: its own task.
- `CHANGELOG.md` and `README.md`: renders of history.

== Dogfood

`just docs::gen` records each `#terminal` capture on these pages from the binary, and a stale transcript fails `just docs::check`. Inline prose examples have no capture and no gate compiles them.

== Goals

+ #Helps(maintainer, to: match-docs-to-code)[because the pages and the binary draw on the same names].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, break-rather-than-hoard).
