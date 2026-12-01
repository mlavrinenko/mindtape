#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Read a record without additionalProperties as open",
  kind: "fix",
  priority: ice(
    impact: 5,
    confidence: 0.6,
    ease: 5,
  ),
  difficulty: 4,
  tags: ("mt", "stateless"),
  assignee: "agent",
  status: proposed(2026, 12, 1),
)

== AS-IS

A record the schema leaves open reads as closed, and the compiled schema repeats that.

+ 🔴 `crates/mindtape/src/config/value_type/parse.rs:389` maps an absent `additionalProperties` to `None`, which means closed.
+ 🔴 `crates/mindtape/src/config/value_type/record.rs:85` rejects a key the record doesn't declare.
+ 🔴 `crates/mindtape/src/config/value_type/parse.rs:97` writes `additionalProperties: false` into `to_schema()`. The validator then agrees with the invented rule.
+ 🔴 `crates/mindtape/src/model/field_descriptor.rs` admits it in prose: "JSON Schema leaves a record open, and this project closes it".

```
$ mt check
error: tasks/one.typ:6: x-meta.b: a record does not declare this key
```

The schema is `{ type = "object", properties = { a = "string" } }`. JSON Schema leaves `b` unconstrained.

== Environment

- `mt` built from `main` at `940b1993`, on Linux.
- A scratch project with `[tasks] roots = ["tasks"]` and one task file.

== TO-BE

- 🟢 A record with no `additionalProperties` accepts a key it doesn't declare, as the standard says.
- 🟢 `to_schema()` writes what the config wrote.
- 🟢 `www/content/config.typ` states the standard rule.

```
$ mt check
ok: 1 task
```

== Changes

- `crates/mindtape/src/config/value_type/parse.rs`: an absent `additionalProperties` reads as open.
- `crates/mindtape/src/config/value_type/record.rs`: `accepts` follows the shape the schema wrote.
- `crates/mindtape/src/model/field_descriptor.rs`: drop the sentence that admits the invented rule.
- `www/content/config.typ`: the closed-record sentence states the standard rule.
- `crates/mindtape/src/config/value_type/tests_record.rs`: a test that an absent `additionalProperties` reads as open.

== Out of scope

- A way to close a record. `additionalProperties = false` already does it.

== Dogfood

The product owner ruled that `mt` checks a value against the schema and nothing more. A record that the schema leaves open is a legal shape, and `mt` refuses a value the schema accepts.

== Goals

+ #Helps(adopter, to: keep-the-engine-agnostic)[a field's type means what JSON Schema says it means].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
