#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Read a $ref to a list the way an inline schema reads",
  x-kind: "fix",
  priority: ice(
    impact: 7,
    confidence: 0.9,
    ease: 8,
  ),
  difficulty: 2,
  tags: ("mt", "stateless"),
  assignee: "agent",
  status: done(2026, 12, 1),
)

== AS-IS

A `$ref` to a list reads as a scalar in three places. `mt` then refuses a valid value.

+ Declare `[tasks.fields.x-f] type = { "$ref" = "schemas/list.json" }`, where the file holds `{ "type": "array", "items": { "type": "string", "format": "date", "enum": ["2026-1-1"] } }`.
+ Write `x-f: (on(2026, 1, 1),)` in a task.
+ 🔴 `mt check` refuses it: ``x-f[0]: `2026-01-01` is not an allowed value``, with `hint: did you mean 2026-01-01?`.
+ 🔴 The same schema written inline accepts the value.
+ 🔴 `mt add` offers a `choice` slot where the inline schema offers `multichoice`.
+ `example_source`, `cardinality` and `allowed_answers` match `Shape::List` directly instead of `resolved()`.

```
$ mt check
error: tasks/a.typ:5: x-f[0]: `2026-01-01` is not an allowed value
hint: did you mean 2026-01-01?
```

== Environment

- `mt` built from `main` at `7a5f0d0a`, on Linux.
- A scratch project whose config declares the `$ref` above.

== TO-BE

- 🟢 A `$ref` to a list reads as a list in every read.
- 🟢 `mt check` accepts `x-f: (on(2026, 1, 1),)` under the `$ref`, as it does inline.
- 🟢 `mt add` offers `multichoice` and wraps the example.

```
$ mt check
ok: 1 task
```

== Changes

- `crates/mindtape/src/model/field_descriptor.rs`: `example_source` and `cardinality` read `ty.is_list()`, and `allowed_answers` reads `self.ty.resolved()`.
- `crates/mindtape/src/model/field_descriptor_validator_tests.rs`: the red test first, a `$ref` to a list whose entry `enum` accepts the value.
- `CHANGELOG.md`: one `[Unreleased] / Fixed` entry.

== Out of scope

- A `$ref` that resolves to a union. `read-a-unions-own-enum-before-its-branch` owns the union reads.

== Dogfood

Not applicable: this repo declares no `$ref` field. `examples/typed-choice` carries the shape.

== Goals

+ #Helps(adopter, to: run-checks-at-the-write)[a `$ref` field refuses no value the inline schema accepts].
+ #Helps(adopter, to: keep-the-engine-agnostic)[one read answers a reference and an inline schema alike].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
