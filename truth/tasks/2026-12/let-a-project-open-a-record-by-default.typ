#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Let a project open a record by default",
  kind: "fix",
  priority: ice(
    impact: 5,
    confidence: 0.9,
    ease: 5,
  ),
  difficulty: 4,
  tags: ("mt", "stateless"),
  assignee: "agent",
  status: proposed(2026, 12, 1),
)

== AS-IS

A record type that doesn't write `additionalProperties` reads as closed, and a project can't change that.

+ 🔴 `crates/mindtape/src/config/value_type/parse.rs` maps an absent `additionalProperties` to `None`, which means closed.
+ 🔴 `crates/mindtape/src/config/value_type/record.rs:85` rejects a key the record doesn't declare.
+ 🔴 `crates/mindtape/src/config/value_type/parse.rs:97` writes `additionalProperties: false` into `to_schema()`. The validator then agrees with the invented rule.
+ 🔴 `additionalProperties = true` says "an open record is not supported yet", though the standard allows it.
+ 🔴 `crates/mindtape/src/model/field_descriptor.rs` admits the invented rule in prose.

```
$ mt check
error: tasks/one.typ:6: x-meta.b: a record does not declare this key
```

The schema is `{ type = "object", properties = { a = "string" } }`. JSON Schema leaves `b` unconstrained.

== Environment

- `mt` built from `main` at `e1402a44`, on Linux.
- A scratch project with `[tasks] roots = ["tasks"]` and one task file.

== TO-BE

- 🟢 A project writes `[tasks.extension-fields] additional-properties = true`, and a record type that doesn't write `additionalProperties` accepts a key it doesn't declare.
- 🟢 A field's `type` that writes `additionalProperties` wins over the project default.
- 🟢 `additionalProperties = true` reads as open in either mode.
- 🟢 `to_schema()` writes what the field and the project wrote.
- 🟢 `www/content/config.typ` states the three-level rule.

```
$ mt check
ok: 1 task
```

== Changes

- `crates/mindtape/src/config/tasks.rs`: the `extension-fields` section, its `additional-properties` key and its `false` default.
- `crates/mindtape/src/config/value_type/parse.rs`: an absent `additionalProperties` reads from the project default, and `true` reads as open.
- `crates/mindtape/src/config/value_type/record.rs`: `accepts` follows the shape the schema wrote.
- `crates/mindtape/src/model/field_descriptor.rs`: drop the sentence that admits the invented rule.
- `www/content/config.typ`: the three-level rule, and the closed-record sentence.
- `schema/config.schema.json`: the new key, through `mt schema --write`.
- `crates/mindtape/src/config/value_type/tests_record.rs`: a record that reads open, and one that writes `false` over an open default.

== Out of scope

- A per-field switch. The field's own `type` already carries one.
- `additionalProperties = {}`. An empty schema stays "not supported yet".

== Dogfood

The product owner ruled that `mt` checks a value against the schema and nothing more, and that a project owns its policy. A record the schema leaves open is a legal shape, and every project reads it as closed.

== Goals

+ #Helps(adopter, to: keep-the-engine-agnostic)[a field's type means what JSON Schema says it means].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
