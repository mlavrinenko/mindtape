#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Let a field example hold a record",
  x-kind: "feat",
  priority: ice(
    impact: 2,
    confidence: 0.95,
    ease: 8,
  ),
  x-difficulty: 2,
  tags: ("mt", "stateless"),
  x-assignee: "agent",
  status: proposed(2026, 12, 6),
)

== AS-IS

A field's `default` and `examples` hold a scalar, so a record field cannot carry one.

+ 🔴 `crates/mindtape/src/config/field_literal.rs:30` `FieldLiteral` holds a string, a number or a boolean.
+ 🔴 `crates/mindtape/src/config/field_literal.rs:59` `TryFrom<toml::Value>` refuses a table and an array.
+ 🔴 `crates/mindtape/src/config/field_names.rs:144` the config refuses a record field's `default` and `examples` with "not supported yet".

```
$ mt check
error: .mindtape/config.toml:11:12: can't parse config: a record is not a literal; `enum`, `default` and `examples` hold a string, a number or a boolean
```

== TO-BE

- 🟢 `FieldLiteral` holds a scalar, a list or a record, recursively.
- 🟢 A record field's `default` and `examples` read a record literal.
- 🟢 A list field's `default` and `examples` read a list literal.
- 🟢 `enum` on a record stays refused: a record's allowed values are a separate feature.
- 🟢 `mt check` fills the built-in template slot from the record example. The warning goes away.
- 🟢 `mt add` writes the record as Typst source.
- 🟢 The schema gains an array and an object branch.

```toml
[tasks.fields.x-priority]
type = { type = "object", properties = {
  impact = { type = "integer", minimum = 1, maximum = 10 },
  confidence = { type = "number", minimum = 0, maximum = 1 },
  ease = { type = "integer", minimum = 1, maximum = 10 },
} }
required = "!terminal"
examples = [{ impact = 3, confidence = 0.9, ease = 6 }]
```

```
$ mt check
ok: 1246 tasks
```

== Changes

- `crates/mindtape/src/config/field_literal.rs`: `List` and `Record` variants, `TryFrom`, `to_hval`, `dict_ref`, `Display`, the schema.
- `crates/mindtape/src/model/field_descriptor.rs`: `literal_of` renders a list or a record through `emit::format::hval_to_typ`.
- `crates/mindtape/src/config/field_names.rs`: `literal_problems` lets `default` and `examples` through on a record, and keeps `enum` refused.
- `crates/mindtape/src/config/field_literal_tests.rs`, `crates/mindtape/src/config/field_names_tests.rs`, `crates/mindtape/src/model/field_descriptor_literal_tests.rs`: the tests.
- `schema/config.schema.json`: regenerate.

== Alternatives

- A `record` key on `FieldConfig`: a second spelling of `default` and `examples`.
- A `Record` variant with no `List`: a record property can be a list, so the literal would refuse a legal record.
- A `toml::Value` in `FieldLiteral`: the type would carry a date and a float/int distinction the config doesn't need, and the schema would lose its `oneOf`.

== Out of scope

- `enum` on a record. A record's allowed values are a list of records, a separate feature.
- A record `default` on a core field. The core fields are scalars.
- The constraint check. `check-a-field-example-against-its-type` carries it.
- The pack's `examples` entry. `ship-the-ice-pack` adds it once this lands.

== Dogfood

The `x-priority` record field's `examples` entry fills the built-in template slot, so `mt check` stops warning.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a record field's example fills the template slot].
+ #Helps(maintainer, to: keep-changes-safe)[a record literal reads the same as a task's record].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, match-docs-to-code, break-rather-than-hoard).
