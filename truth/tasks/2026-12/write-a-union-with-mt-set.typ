#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Write a union with mt set",
  x-kind: "fix",
  priority: ice(
    impact: 5,
    confidence: 0.8,
    ease: 6,
  ),
  difficulty: 3,
  tags: ("mt", "cli", "stateless"),
  assignee: "agent",
  status: done(2026, 12, 1),
)

== AS-IS

A union field reads as a record in three places, so `mt set` refuses a value the type accepts.

+ Declare `[tasks.fields.x-goals] type = { oneOf = [{ const = "neutral" }, { type = "object", properties = { reason = "string" } }] }`.
+ Run `mt set a x-goals=neutral`.
+ 🔴 `mt set` says `a record field is a hand edit: 'x-goals'`. The field is not a record, and `neutral` is what the scalar branch holds.
+ 🔴 `mt set a x-goals.reason=helps` works. `mt set` blocks only the whole-value form.
+ 🔴 A union with no scalar branch and a `default` says `a record's values belong to its leaves`.
+ 🔴 A union's record branch reports at the root, so a leaf `enum` miss loses the leaf path.
+ 🔴 `mt add` gives a union of an `integer` and a record a `string` slot.

```
$ mt set a x-goals=neutral
error: a record field is a hand edit: 'x-goals'
hint: set one leaf at a time with mt set <task> <path>=<value>
```

== Environment

- `mt` built from `main` at `7a5f0d0a`, on Linux.
- A scratch project whose config declares the union above.

== TO-BE

- 🟢 `mt set a x-goals=neutral` writes the scalar branch.
- 🟢 A union with no scalar branch says not supported yet, not that it is a record.
- 🟢 A union's record branch names the leaf it rejects.
- 🟢 `mt add` gives the slot the scalar branch's kind.

```
$ mt set a x-goals=neutral
ok: 1 task
```

== Changes

- `crates/mindtape/src/model/writable.rs`: `shape_of` answers a `Union` from its first branch that has a shape.
- `crates/mindtape/src/config/field_names.rs`: `record_problems` fires only for a `Record`.
- `crates/mindtape/src/model/field_refusal.rs`: a union's `oneOf`/`anyOf` refusal descends into the nested error and names the leaf.
- `crates/mindtape/src/template/add_slots.rs`: `slot_kind` follows a union's scalar branch.
- `crates/mindtape/src/model/writable_tests.rs`: the red test first, a union written whole.
- `CHANGELOG.md`: one `[Unreleased] / Fixed` entry.

== Out of scope

- A union of two scalar branches. `express-a-union-of-shapes-in-a-field-type` refused it and that refusal stays.
- `allOf`, `not` and `if`/`then`/`else`.

== Dogfood

Not applicable: this repo doesn't declare a union field. `examples/typed-choice` carries the shape.

== Goals

+ #Helps(adopter, to: run-checks-at-the-write)[`mt set` writes a union's scalar branch].
+ #Helps(adopter, to: explain-itself)[a union's refusal specifies the leaf it rejects].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, match-docs-to-code).
