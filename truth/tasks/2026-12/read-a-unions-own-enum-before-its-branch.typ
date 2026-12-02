#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Read a union's own enum before its branch",
  x-kind: "fix",
  priority: ice(
    impact: 7,
    confidence: 0.9,
    ease: 7,
  ),
  difficulty: 2,
  tags: ("mt", "stateless"),
  assignee: "agent",
  status: done(2026, 12, 1),
)

== AS-IS

A union's own `enum` never reaches the reader. `mt check` then accepts a value the schema refuses.

+ Declare `[tasks.fields.x-f] type = { oneOf = [{ type = "string", enum = ["a", "b"] }, { type = "object", properties = { reason = "string" } }], enum = ["a"] }`.
+ Write `x-f: "b"` in a task.
+ 🔴 `mt check` accepts it. The schema allows only `"a"`.
+ 🔴 `allowed` reads `ty.entry_type()`, which for a union is the scalar branch, so the union's own `enum` never reaches the reader.
+ 🔴 `allowed_answers` then treats the union as a scalar and skips the root-level `enum` refusal the validator gives.
+ Remove the scalar branch's `enum` and `mt` enforces the union-level `enum`, which proves the two collide at one pointer.

```
$ mt check
ok: 1 task
```

== Environment

- `mt` built from `main` at `7a5f0d0a`, on Linux.
- A scratch project whose config declares the union above.

== TO-BE

- 🟢 A union's own `enum` and `const` reach the reader.
- 🟢 `mt check` refuses `"b"` and names `"a"`.
- 🟢 A union whose scalar branch carries the `enum` keeps reading that branch's set.

```
$ mt check
error: tasks/a.typ:6: x-f: `b` is not an allowed value
hint: use one of: a
```

== Changes

- `crates/mindtape/src/model/field_descriptor.rs`: `allowed` reads the union's own `enum` before the entry type's, and `allowed_answers` answers `false` for a `Union` so the validator reads the branch.
- `crates/mindtape/src/model/field_descriptor_validator_tests.rs`: the red test first, a union whose own `enum` is narrower than its branch's.
- `CHANGELOG.md`: one `[Unreleased] / Fixed` entry.

== Out of scope

- A union of two record branches. `express-a-union-of-shapes-in-a-field-type` refused it and that refusal stays.

== Dogfood

Not applicable: this repo doesn't declare a union field. `examples/typed-choice` carries the shape.

== Goals

+ #Helps(adopter, to: run-checks-at-the-write)[a union refuses every value its own `enum` excludes].
+ #Helps(adopter, to: keep-the-engine-agnostic)[the reader and the validator answer for the same keyword].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
