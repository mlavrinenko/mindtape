#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Match a flip into a terminal status with `into_terminal()`",
  x-kind: "feat",
  x-priority: (
    impact: 6,
    confidence: 0.9,
    ease: 7,
  ),
  x-difficulty: 2,
  tags: ("mt", "stateless"),
  x-assignee: "agent",
  status: done(2026, 12, 10),
)

== AS-IS

A hook that acts on a closed task must list every terminal status by name.

+ Mark a fourth status `terminal = true` in `[[tasks.status]]`.
+ 🔴 A hook written as `into("done") || into("cancelled") || into("failed")` misses it, and nothing reports the miss.

== TO-BE

- 🟢 `into_terminal()` matches the flip whose target status carries `terminal = true`.
- 🟢 It composes with the filter language and with `into("name")`.
- 🟢 A hook that uses it in a legend with no terminal status is a config error.

```toml
[[on.flip]]
when = "into_terminal()"
before = [{ run = "just archive" }]
```

== Changes

- `crates/mindtape/src/config/hooks/into.rs`: add `into_terminal` to the scanner, and desugar it per transition from the legend's terminal set.
- `crates/mindtape/src/config/hooks/mod.rs`: pass the legend to `fires`, and name the predicate in the `when` schema description.
- `crates/mindtape/src/config/hooks/validate.rs`: refuse `into_terminal()` when no status is terminal, and in an `[[on.rm]]` `when`.
- `crates/mindtape/src/config/hooks/into_tests.rs`: the red test first.
- `crates/mindtape/src/config/hooks/tests.rs`, `crates/mindtape/src/config/warnings.rs`: the new `desugar_into` argument.
- `crates/mindtape/src/commit/task_expr_tests.rs`: a commit rule still refuses the predicate.
- `www/content/hooks.typ`, `www/content/filters.typ`, `skills/mindtape/references/filters.md`: document the predicate.
- `schema/`, `CHANGELOG.md`: the regenerated schema and the release note.

== Alternatives

- List every terminal status in `when`: works today, and silently misses a status added later.
- Read the task after the write: `when = "terminal"` works as written, and every hook that names the status it leaves breaks.

== Out of scope

- `into(...)` taking a status class. `into_terminal()` is the one class this needs.

== Dogfood

This repo's `close-only-on-fresh-gate` keeps its three `into(...)` calls. `into_terminal()` is for the archive hook a project writes.

== Goals

+ #Helps(adopter, to: keep-the-engine-agnostic)[the legend says which statuses are terminal, and the hook references the class, not the list].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
