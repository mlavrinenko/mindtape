#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Name the key a record refusal rejects",
  x-kind: "fix",
  priority: ice(
    impact: 6,
    confidence: 0.9,
    ease: 6,
  ),
  difficulty: 3,
  tags: ("mt", "stateless"),
  assignee: "agent",
  status: done(2026, 12, 1),
)

== AS-IS

A record stays closed by default, and the refusal says the value is not a record.

+ Declare `[tasks.fields.x-goals] type = { type = "object", properties = { effect = "string" } }`.
+ Write `x-goals: (effect: "helps", extra: "x")`.
+ 🔴 `mt check` says `x-goals: takes a record, got ("effect": "helps", "extra": "x")`. The value is a record.
+ 🔴 The hint quotes the schema, which accepts the value, so the reader cannot tell that `extra` is the problem.
+ 🔴 `to_schema()` doesn't write `additionalProperties`. The validator leaves the record open while the shape check closes it.
+ 🔴 A record field's `default` says `declare [tasks.fields.x-goals.fields.<leaf>]`. `mt` refuses that table: `unknown field 'fields'`.
+ 🔴 A record where a scalar belongs says `can't parse config: data did not match any variant of untagged enum FieldLiteral`.

```
$ mt check
error: tasks/a.typ:5: x-goals: takes a record, got ("effect": "helps", "extra": "x")
hint: [tasks.fields.x-goals] declares `type = { type = "object", properties = { effect = "string" } }`
```

== Environment

- `mt` built from `main` at `7a5f0d0a`, on Linux.
- A scratch project whose config declares the record above.

== TO-BE

- 🟢 The refusal specifies the key the record doesn't declare: `x-goals.extra: a record does not declare this key`.
- 🟢 `to_schema()` writes `additionalProperties = false` for a closed record. The schema then says what `mt` checks.
- 🟢 A record field's `default` names `type.properties`, not a table `mt` refuses.
- 🟢 A record where a scalar belongs says a sentence, not a serde variant name.

```
$ mt check
error: tasks/a.typ:5: x-goals.extra: a record does not declare this key
hint: [tasks.fields.x-goals] declares `type = { type = "object", properties = { effect = "string" } }`
```

== Changes

- `crates/mindtape/src/config/value_type/parse.rs`: `to_schema()` writes `additionalProperties = false` for a closed record.
- `crates/mindtape/src/model/field_refusal.rs`: the record refusal specifies the undeclared key.
- `crates/mindtape/src/config/field_names.rs`: `record_problems` names `type.properties`.
- `crates/mindtape/src/config/field_literal.rs`: a custom `Deserialize` refuses a record with a sentence.
- `crates/mindtape/src/model/field_descriptor_validator_tests.rs`: the red test first, an undeclared key.
- `CHANGELOG.md`: one `[Unreleased] / Fixed` entry.

== Out of scope

- Opening a record by default. The closed default stays, and `additionalProperties` opens it.
- A record literal in `default`, `enum` or `examples`. The refusal says so in a sentence.

== Dogfood

Not applicable: this repo doesn't declare a record field. `examples/typed-choice` carries the shape.

== Goals

+ #Helps(adopter, to: explain-itself)[a refusal specifies the key it rejects, not the whole value].
+ #Helps(adopter, to: run-checks-at-the-write)[the schema `mt` compiles says what `mt` checks].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, match-docs-to-code).
