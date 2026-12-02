#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Make the shape check agree with the validator",
  x-kind: "fix",
  priority: ice(
    impact: 4,
    confidence: 0.9,
    ease: 6,
  ),
  difficulty: 3,
  tags: ("mt", "stateless"),
  assignee: "agent",
  status: done(
    2026,
    12,
    1,
  )[forced past failing gate: "mmz --is-fresh --tag gate"],
)

== AS-IS

The shape check is a second type checker, and it disagrees with the validator twice.

+ 🔴 `crates/mindtape/src/config/value_type/atoms.rs:64-74` matches `Atom::Int` against `HVal::Int` alone. JSON Schema `integer` matches any number with a zero fractional part.
+ 🔴 `crates/mindtape/src/model/field_descriptor.rs:336` returns `type_refusal` for any value the shape rejects, and `crates/mindtape/src/model/field_refusal.rs:107` names the whole shape.

```
$ mt check
error: tasks/one.typ:6: x-count: takes an integer, got 3.0
$ mt check
error: tasks/one.typ:6: x-meta: takes a record, got ("a": 1)
```

The second value is a record. The leaf `a` holds the wrong type.

== Environment

- `mt` built from `main` at `940b1993`, on Linux.
- A scratch project with `[tasks] roots = ["tasks"]` and one task file.

== TO-BE

- 🟢 `type = "integer"` accepts `3.0`.
- 🟢 A record leaf that holds the wrong type names that leaf.

```
$ mt check
error: tasks/one.typ:6: x-meta.a: takes a string, got 1
```

== Changes

- `crates/mindtape/src/config/value_type/atoms.rs`: `Atom::Int` accepts a float with a zero fractional part.
- `crates/mindtape/src/model/field_descriptor.rs`: a record that the shape rejects descends to the leaf the validator names.
- `crates/mindtape/src/config/value_type/tests.rs`: a test that `3.0` reads as an integer.
- `crates/mindtape/src/model/field_descriptor_tests.rs`: a test that a record leaf reports the leaf.

== Out of scope

- Removing `Shape::accepts`. It answers a question the validator cannot: which shape a value has before a schema exists.

== Dogfood

A user who writes `3.0` for an integer field reads a refusal that contradicts the schema they wrote. A user who mistypes one leaf reads a refusal about the whole record.

== Goals

+ #Helps(adopter, to: run-checks-at-the-write)[a refusal reports the value that broke the schema].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
