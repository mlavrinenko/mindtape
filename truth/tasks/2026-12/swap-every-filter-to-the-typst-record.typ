#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Swap every filter to the Typst record",
  x-kind: "refactor",
  x-priority: (
    impact: 5,
    confidence: 0.95,
    ease: 5,
  ),
  x-difficulty: 3,
  tags: ("mt", "stateless"),
  x-assignee: "agent",
  status: done(2026, 12, 14),
  links: depends-on(
    "read-a-task-as-a-typst-record.typ",
  ),
)
== AS-IS

A filter is an `evalexpr` tree that `filter/eval.rs` walks with a word list this crate owns.

+ Run `mt ls '!terminal && has_tag("found")'`. The tree walk answers `terminal` and `has_tag` from Rust.
+ Run `mt ls 'estimate.src-files > 3'`. The walk reads the leaf itself, because a record has no value to compare.
+ 🔴 Changing what a name means is a Rust edit, a registry edit and a doc note. A project cannot add one.

== TO-BE

- 🟢 `Filter` keeps `parse`, `matches_with`, `names`, `check_declared`, `check_statuses` and `view_refs`. Inside, `parse` compiles one Typst function over the task record and `matches_with` calls it.
- 🟢 Fields bind bare from the record. `task` and `tasks` are the record and the set. `terminal`, `ready`, `blocked` and `old` bind as values, and `in_view("name")` resolves through the config.
- 🟢 The words a project already writes stay alive as Typst functions the prelude generates. This task changes the engine and no project's config.
- 🟢 One compile per distinct source, cached for the run. `mt ls` over 1,269 tasks pays about 20 ms for every filter.

== Changes

- `crates/mindtape/src/filter/prelude.rs`: the Typst source defining the words above, generated once per compile, plus the `terminal`, `ready`, `blocked` and `old` bindings the caller injects.
- `crates/mindtape/src/filter/mod.rs`: `Filter` holds a compiled query. `parse` compiles, `matches_with` calls, and the introspection methods read the wrapper's binding list.
- `crates/mindtape/src/filter/context.rs`: the task record and the set, built once per `select()` rather than per task.
- `crates/mindtape/src/filter/tests.rs`: the match-all filter, an empty source and a failed compile keep their current answers.
- `crates/mindtape/src/filter/eval.rs` and `predicates.rs`: keep only what the prelude cannot express. The rest goes with `evalexpr` in the last task.
- The compile runs on the first match, not inside `parse`: the prelude needs the config, which `parse` does not take. `check-a-query-when-the-config-loads` moves the compile to load.


== Out of scope

- Other surfaces: conditions, display rules, commit rules, formula collectors and board cells keep `evalexpr` until their own task.
- Retiring the helper words. They survive exactly one wave. This diff stays reviewable.
- `--sort`, `--json` and the table renderer.

== Dogfood

Every listing in this repo, `mt ls`, `mt rm`, `mt graph`, the views and the hooks, runs through the one `Filter` this task rewrites.

== Goals

+ #Helps(adopter, to: beat-markdown)[because a field reaches a query as a value and a misspelled name is a compile error].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
