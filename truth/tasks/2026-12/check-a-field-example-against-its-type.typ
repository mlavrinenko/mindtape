#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Check a field example against its type",
  x-kind: "feat",
  priority: ice(
    impact: 3,
    confidence: 0.9,
    ease: 6,
  ),
  x-difficulty: 3,
  tags: ("mt", "stateless"),
  x-assignee: "agent",
  status: proposed(2026, 12, 6),
  links: depends-on("let-a-field-example-hold-a-record.typ"),
)

== AS-IS

The config checks a field's `default` and `examples` against the field's type, not its constraints.

+ 🔴 `crates/mindtape/src/config/field_names.rs:152` `literal_problems` calls `canonical_text`, which parses the literal against the type and ignores `minimum`, `maximum` and `enum`.
+ 🔴 `crates/mindtape/src/config/field_names.rs:51` `validate_field_names` takes `&TasksConfig`, so it cannot reach the field's `SchemaValidator`.
+ 🔴 `examples = [99]` on `{ type = "integer", minimum = 0, maximum = 10 }` passes `mt check`.

```toml
[tasks.fields.x-score]
type = { type = "integer", minimum = 0, maximum = 10 }
examples = [99]
```

```
$ mt check
ok: 1 task
```

== TO-BE

- 🟢 `mt` checks every `default` and `examples` entry against the field's `SchemaValidator`, including `minimum`, `maximum`, `enum`, `pattern` and `required`.
- 🟢 `mt` checks a record example's every leaf against the property's type and constraints.
- 🟢 `mt` checks a list example's every element against the item type.
- 🟢 The message spells the path: `tasks.fields.x-score.examples[0]: 99 is not at most 10`.
- 🟢 `mt` checks a `default` the same way.
- 🟢 The check runs at config load, so `mt check` and `mt add` refuse the config before a task reads it.

```toml
[tasks.fields.x-score]
type = { type = "integer", minimum = 0, maximum = 10 }
examples = [99]
```

```
$ mt check
error: .mindtape/config.toml:10: tasks.fields.x-score.examples[0]: 99 is not at most 10
```

== Changes

- `crates/mindtape/src/config/field_names.rs`: `literal_problems` reads the field's `SchemaValidator` and reports its `Refusal` with the leaf path.
- `crates/mindtape/src/config/semantic.rs`: pass `self` so `validate_field_names` reaches `field_validator`.
- `crates/mindtape/src/model/field_refusal.rs`: a config-literal renderer beside `render_refusal`, without a task.
- `crates/mindtape/src/config/field_names_tests.rs`: the tests, a scalar over its maximum and a record leaf over its maximum.

== Alternatives

- A `Shape::accepts` check: it checks the type and ignores the constraints, which is the hole.
- A hand-written walk over `minimum`, `maximum` and `enum`: a second validator that drifts from the schema.
- A check at `mt add` only: `mt check` reads a config a project already committed. The refusal comes too late.

== Out of scope

- The record literal. `let-a-field-example-hold-a-record` carries it.
- A `default` that `mt add` fills. The same check covers it.
- A `$ref` schema. The validator already resolves it.

== Dogfood

The `x-priority` example's `impact = 3` sits inside `1..10`, and the check proves it before a task copies it.

== Goals

+ #Helps(adopter, to: run-checks-at-the-write)[an example a task cannot follow fails the config load].
+ #Helps(maintainer, to: keep-changes-safe)[one validator checks a task's value and a config's example].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, match-docs-to-code, break-rather-than-hoard).
