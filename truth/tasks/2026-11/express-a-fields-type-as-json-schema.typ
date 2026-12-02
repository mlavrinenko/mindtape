#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Express a field's type as JSON Schema",
  x-kind: "feat",
  priority: ice(
    impact: 5,
    confidence: 0.8,
    ease: 5,
  ),
  difficulty: 3,
  tags: ("stateless",),
  status: done(2026, 11, 29),
  assignee: "agent",
)

== AS-IS

A field's `type` and a collector's `returns` spell a bespoke type expression, not JSON Schema.

+ Declare `[tasks.fields.x-points] type = ["number"]` for a list of numbers.
+ 🔴 `mt` reads it as a list, while JSON Schema reads `type: ["number"]` as a union of one type, a number. The same text means two things.
+ 🔴 `mt` refuses `{ type = "array", items = "number" }`, the spelling JSON Schema gives a list.
+ Anyone who knows JSON Schema reads a list of numbers and finds `mt` has no such spelling.

== TO-BE

- 🟢 `type` and `returns` take JSON Schema: `"number"`, `{ type = "array", items = "number" }`, `{ type = "object", properties = { effect = "string" }, required = ["effect"] }`.
- 🟢 `type = ["string"]` is a union of one type, a string, as the standard says. `["string", "null"]` is the nullable spelling.
- 🟢 `path` and `date` stay as sugar for `{ type = "string", format = "path" }` and `{ type = "string", format = "date" }`.
- 🟢 `mt` refuses a schema the closed `Shape` enum cannot express, with a `Problem` naming the JSON pointer and the keyword.
- 🟢 `describe` prints the writable form. Every hint then shows a form the parser reads.

```toml
[tasks.fields.x-points]
type = { type = "array", items = "number" }

[tasks.fields.x-goals]
type = { type = "object", properties = { effect = "string" }, required = ["effect"] }
```

== Changes

- `crates/mindtape/src/config/value_type/shape.rs`: `Shape`, `Record`, `Constraints`, the eight reads and `describe`.
- `crates/mindtape/src/config/value_type/parse.rs`: `from_schema`, `to_schema`, the atom shorthand and every refusal.
- `crates/mindtape/src/config/value_type/atoms.rs`: `Atom` and `Atoms`, the union of scalar atoms.
- `crates/mindtape/src/config/value_type/mod.rs`: `DeclaredType`, the `Shape` serde and `JsonSchema` impls, the re-exports.
- `crates/mindtape/src/config/value_type/tests.rs`: `value_type_tests.rs` moved and translated, plus the union, nullable and refusal cases.
- `crates/mindtape/src/model/field_descriptor.rs`: `spelled()` deleted, its two call sites read `describe()`.
- `crates/mindtape/src/config/*.rs`: the `ValueType`→`Shape` and `ValueAtom`→`Atom` rename, and the hints that still spell the retired form.
- `crates/mindtape/src/model/*.rs`: the same rename, and the `ExtraField` `Eq` derive dropped for `PartialEq`.
- `crates/mindtape-cli/src/**`: the same rename across the commands, the renderers and the integration tests.
- `schema/config.schema.json`: re-blessed.

== Alternatives

- Keeping `ValueType` beside a JSON Schema reader: two type languages, and the owner forbade a second one.
- A `serde_json::Value` inside `Shape`, read by the eight reads: `is_scalar` would then be a runtime walk, not a match the compiler proves total.
- Refusing `type = ["string"]`: the standard says it is a union of one type, and anyone who knows JSON Schema expects a string.
- Refusing `{ type = "object" }` with no `properties`: the standard reads it as an object with any properties. Our `additionalProperties` default closes it, so it is the empty closed record and doesn't need a refusal.
- A `oneOf` or `anyOf` branch: the eight reads go partial, and a sibling task owns the union.

== Out of scope

- `oneOf` and `anyOf`. A sibling task makes the eight reads answer a union.
- The compiled validator. A sibling task compiles the schema into one.
- `examples/` and `www/generated/config-schema.json`. They land with the keys.
- `crates/mindtape/src/config/mod.rs`'s module-map comment. The owner updates it.

== Dogfood

Not applicable: no config in the tree writes `type` yet, so the new spelling has no caller until a field declares one.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project writes the type it already knows from JSON Schema, so adopting a field doesn't need a new vocabulary].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
