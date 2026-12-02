#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Drop the dead schema branches",
  x-kind: "fix",
  priority: ice(
    impact: 3,
    confidence: 0.8,
    ease: 7,
  ),
  difficulty: 2,
  tags: ("mt", "stateless"),
  assignee: "agent",
  status: done(2026, 12, 1),
)

== AS-IS

The migration left one dead branch and four accessors with no production caller.

+ Read `crates/mindtape/src/config/schema_subset.rs`.
+ 🔴 `subschemas` walks `$defs`, which `REFUSED` refuses before `compile` runs, so the branch is unreachable.
+ 🔴 `schema_subset_tests.rs` exercises it by calling `load_refs` with a schema `mt` would refuse.
+ 🔴 `Atoms::kinds`, `Record::required`, `Record::additional` and `Shape::union` have no caller outside tests.

```
$ grep -rn 'Shape::union(' crates/ --include=*.rs
crates/mindtape/src/config/value_type/tests_union.rs:68:    let shape = Shape::union(
```

== Environment

- `mt` built from `main` at `7a5f0d0a`, on Linux.
- `crates/mindtape/src/config/`.

== TO-BE

- 🟢 `subschemas` walks no keyword `REFUSED` refuses.
- 🟢 `mt` drops the four accessors, or gives each a production caller.
- 🟢 `just check` passes with no test deleted to make it pass.

```
$ grep -rn 'Shape::union(' crates/ --include=*.rs
(no output)
```

== Changes

- `crates/mindtape/src/config/schema_subset.rs`: `subschemas` drops `$defs`.
- `crates/mindtape/src/config/schema_subset_tests.rs`: the `$defs` case goes with it.
- `crates/mindtape/src/config/value_type/atoms.rs`, `record.rs`, `shape.rs`: the four accessors go.
- `CHANGELOG.md`: one `[Unreleased] / Removed` entry.

== Out of scope

- `Atom::Path`. It is the one atom with no JSON Schema counterpart, and `count_paths()` needs it.
- The `UNEXERCISED` list in `field_descriptor_corpus_tests.rs`. `read-a-ref-to-a-list-the-way-an-inline-schema-reads` and `read-a-unions-own-enum-before-its-branch` add the cases it lacks.

== Dogfood

Not applicable: this repo doesn't declare such a field.

== Goals

+ #Helps(maintainer, to: keep-changes-safe)[no branch survives that no input can reach].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, match-docs-to-code).
