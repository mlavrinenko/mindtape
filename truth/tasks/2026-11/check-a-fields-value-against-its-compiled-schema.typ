#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Check a field's value against its compiled schema",
  kind: "feat",
  priority: ice(
    impact: 5,
    confidence: 0.8,
    ease: 5,
  ),
  difficulty: 3,
  tags: ("stateless",),
  assignee: "agent",
  status: proposed(2026, 11, 30),
)

== AS-IS

A field's `type` spells constraints, and `mt check` reads the shape alone.

+ Declare `[tasks.fields.x-points] type = { type = "integer", minimum = 1 }`.
+ Write `x-points: 0` in a task.
+ 🔴 `mt check` accepts it, because `Shape::accepts` reads the shape and never the constraints.

== TO-BE

- 🟢 `Config` carries a side table of compiled validators, keyed by field name, built once per config load.
- 🟢 `Descriptor::breaches` asks the compiled validator after the shape check, so `minimum`, `enum`, `pattern` and `format` refuse a value.
- 🟢 The base a `$ref` resolves against is the directory of the config file that declared the field.
- 🟢 A value the constraints refuse draws a `Problem` naming the schema and the key that declares it.

```
$ mt check
error: tasks/2026-11/score-the-backlog.typ:3: x-points: 0 is outside `type = { type = "integer", minimum = 1 }`
hint: [tasks.fields.x-points] declares it
```

== Changes

- `crates/mindtape/src/config/schema_validator.rs`: `FieldValidators`, the side table and its builder.
- `crates/mindtape/src/config/mod.rs`: the `field_validators` field on `Config` and its reader.
- `crates/mindtape/src/config/layers.rs`: build the table in `build_typed`, and the base directory each field's `$ref` resolves against.
- `crates/mindtape/src/config/origins.rs`: the directory of the file that set a key or any key under it.
- `crates/mindtape/src/model/field_descriptor.rs`: the validator on `Descriptor`, and the constraint refusal.
- `crates/mindtape-cli/tests/it/field_type_e2e.rs`: the three refusals and the value that passes.
- `examples/estimates/.mindtape/config.toml`: a constrained field the fixture holds a valid value for.

== Alternatives

- A `SchemaValidator` inside `Config`: it has no `PartialEq`, `Serialize` or `JsonSchema`, so every derive on `Config` breaks.
- Compiling per task: one compile per field per task, and a schema error would surface once per task rather than once per load.
- The validator alone, without `Shape::accepts`: JSON Schema leaves a record open, and this project closes it, so an extra key would start passing.
- A `OnceLock` on `DeclaredType`: it breaks the `Clone` and `PartialEq` the descriptor needs.

== Out of scope

- `$ref` in a field's `type`. `Shape::from_schema` refuses the keyword, and a field cannot spell one yet. A sibling task adds the shape that carries it.
- The collector's `returns`. `crates/mindtape/src/collect/typst.rs` keeps `Shape::accepts` until its own task.
- `truth/goal-dsl.typ` and the `x-goals` dogfood. That system is out of scope.

== Dogfood

Not applicable: no config in the tree writes a constraint yet, so the validator has no project to refuse. `examples/estimates` gains one, and `just check-examples` runs it.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project writes the constraint it already knows from JSON Schema, and `mt` enforces it].
+ #Helps(adopter, to: run-checks-at-the-write)[the constraint is a config key, and `mt check` refuses what it rejects].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
