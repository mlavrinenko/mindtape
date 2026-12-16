#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Use Typst as the one expression engine",
  x-kind: "decision",
  x-priority: (
    impact: 5,
    confidence: 0.95,
    ease: 8,
  ),
  x-difficulty: 2,
  tags: ("mt", "stateless"),
  x-assignee: "agent",
  status: done(2026, 12, 16),
)
== AS-IS

An expression is `evalexpr`'s: a tree this crate walks itself, with one hand-written word list per surface.

+ Run `mt ls 'has_tag("found")'`. `Filter::parse` builds an `evalexpr` tree and `crates/mindtape/src/filter/eval.rs` walks it, answering each name from a Rust registry.
+ Run `mt config show --resolved`. A filter, a condition, a commit rule, a task-scope rule, a formula collector and a board cell each carry their own words and comparison rules in Rust.
+ 🔴 A date reaches a filter as text. `modified == status.date` compares two strings. Recognising that took a `date()` function rather than a value.
+ 🔴 A misspelled name is a per-task violation, not one error at config load, because nothing compiles the expression.

== TO-BE

- 🟢 Typst is the one expression engine. `evalexpr` leaves `Cargo.toml`, and a project's query is its own Typst, compiled once and called per row.
- 🟢 A field reads as a bare name (`priority`, `x-due`). `task` is the record, `tasks` the loaded set, and CLI and config take the same strings.
- 🟢 Each surface is a record: a task, the ambient facts, a commit, a board cell, a record's leaves.
- 🟢 A misspelled name is a compile error that points at the author's line and column.
- 🟢 Every commit passes `just check`: a surface's task migrates the configs that spell it.
- 🟢 Measured on 1,269 tasks: 1.4 ms to compile, 4.3 µs per task, 5.5 ms per set.

== Changes

- `truth/tasks/2026-12/use-typst-as-the-one-expression-engine.typ`: the decision, and the sequence of filed stems below, each one agent's hour.

```text
compile-a-typst-query-once-and-call-it-per-task   done
read-a-task-as-a-typst-record                     done
swap-every-filter-to-the-typst-record               done
rewrite-the-filter-tests-on-the-record                done
rewrite-the-string-filter-tests-on-typst                done
rewrite-the-set-and-view-filter-tests-on-typst     done
migrate-this-repos-own-filters-to-typst             done
retire-the-helper-words-for-their-typst-spelling      done
check-a-query-when-the-config-loads                       done
rewrite-the-filters-page-for-typst                               done
run-the-ls-conditions-on-typst                              done
read-display-when-as-typst done
read-a-commit-as-a-typst-record                         done
score-a-formula-in-typst done
filter-board-columns-through-typst done
rewrite-the-condition-and-commit-docs-for-typst done
delete-evalexpr done
```

== Alternatives

- Grow `evalexpr` with more functions: every new word is Rust, which is the thing this decision removes, and a date still crosses the boundary as text.
- Adopt an embedded scripting language: a second language beside the Typst a project already writes for rules.
- Keep `evalexpr` for the small surfaces and Typst for the big one: two engines to keep in step, which is the defect.
- Evaluate a fresh Typst world per task, as `[[tasks.rules]]` does: 164 µs per task, 38 times the compiled route.

== Out of scope

- The `--sort` registry: sorting a named field is its own decision.
- The `ready` collector: it resumes once the filter reads Typst, not before.
- Whether `changed(...)` and `touches(...)` are native functions or precomputed values: the filter swap settles it.

== Dogfood

This repo's own config is the first project migrated, and every filter in the backlog is rewritten in the same wave.

== Goals

+ #Helps(adopter, to: keep-the-engine-agnostic)[because a project's query stops being a Rust vocabulary and becomes the project's own Typst].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
