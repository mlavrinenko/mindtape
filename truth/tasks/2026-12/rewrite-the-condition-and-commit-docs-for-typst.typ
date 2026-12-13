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
  status: proposed(2026, 12, 11),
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

- `www/content/conditions.typ` and `www/content/commit-rules.typ`: prose, tables and captures.
- `www/content/commit-rules/scope.typ` and `www/content/hooks.typ`: the examples that quote a rule.
- `www/utils/condition-function-notes.typ` and `www/generate-*.sh`: the notes file and the scripts that record the captures.

== Out of scope

- The filters page: its own task.
- `CHANGELOG.md` and `README.md`: renders of history.

== Dogfood

Every example on these pages is a capture of this repo's own rules. A wrong sentence fails `just docs::check`.

== Goals

+ #Helps(maintainer, to: match-docs-to-code)[because the pages and the binary draw on the same names].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, break-rather-than-hoard).
