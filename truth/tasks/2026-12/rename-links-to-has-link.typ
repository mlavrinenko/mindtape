#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Rename `links()` to `has_link()`",
  x-kind: "refactor",
  priority: ice(
    impact: 3,
    confidence: 0.95,
    ease: 10,
  ),
  difficulty: 1,
  tags: ("mt", "stateless"),
  x-assignee: "agent",
  status: done(2026, 12, 11),
)

== AS-IS

The word `links` names a predicate, so a task's edge list cannot take that name in an expression.

+ Run `mt ls 'links("depends-on")'` in a project.
+ 🔴 The predicate answers whether the task carries an edge of that kind, and an expression that reads the edge list needs the same word for the field.
+ 🔴 One registry holds both names, so the field would take another spelling for no reason but the collision.

```
$ mt ls 'links("depends-on")'
SLUG#  STATUS    READY    TITLE                          FILE
2q0    proposed  blocked  Throttle failed logins per IP  tasks/throttle-failed-logins-per-ip.typ
```

== TO-BE

- 🟢 `has_link("kind")` matches a task with at least one `links:` edge of that kind, beside `has_tag`.
- 🟢 The old spelling fails as an unknown function, with no alias.
- 🟢 `links` is free for the task's edge list.

```
$ mt ls 'has_link("depends-on")'
SLUG#  STATUS    READY    TITLE                          FILE
2q0    proposed  blocked  Throttle failed logins per IP  tasks/throttle-failed-logins-per-ip.typ
```

== Changes

- `crates/mindtape/src/filter/eval.rs`: the registry entry and the name its argument error prints.
- `crates/mindtape/src/filter/links.rs`, `filter/mod.rs`, `model/mod.rs`: the doc comments that spell the predicate.
- `crates/mindtape/src/filter/tests.rs`: the test name, its filters and its comment.
- `.mindtape/config.toml`: the finding rule's `assert`.
- `www/utils/filter-function-notes.typ` and `www/generate-reference.sh`: the function note and the captured command.
- `skills/mindtape/references/filters.md`: the reference bullet.
- `.config/outdatty.lock`: the `filter-docs` re-record.

== Alternatives

- `edge("kind")`: the docs call an entry an edge, but `has_link` pairs with the `has_tag` the language already spells.
- `link_kind("kind")`: reads like a value rather than a test.
- Keep `links()` and name the field `edges`: the task file writes `links:`, so the field keeps that word and the predicate moves.

== Out of scope

- The `any(links, …)` form that retires the predicate. The expression language reads a list and a callback first.

== Dogfood

The product owner asked for the rename as soon as the collision appeared. The field keeps the word the task DSL writes. This repo's finding rule, the docs function table, the skill reference and a captured `mt ls` run spell `has_link`.

== Goals

+ #Helps(maintainer, to: break-rather-than-hoard)[one spelling, no alias, and the old name fails at load].
+ #Helps(adopter, to: keep-the-engine-agnostic)[the field keeps the word the task file writes rather than one the registry reserved].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
