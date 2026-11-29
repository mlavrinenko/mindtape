#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Resolve a field type's $ref against the config directory",
  kind: "dev",
  priority: ice(
    impact: 4,
    confidence: 0.9,
    ease: 4,
  ),
  difficulty: 4,
  links: (
    (
      task: "check-a-fields-value-against-its-compiled-schema.typ",
      kind: "surfaced-by",
      note: none,
    ),
  ),
  tags: ("found", "tooling", "stateless"),
  assignee: "agent",
  status: proposed(2026, 11, 30),
)

== AS-IS

A finding records one fact about one path, with the evidence that shows it.

+ Wiring the compiled validator into `Descriptor::breaches` for `check-a-fields-value-against-its-compiled-schema`
+ 🔴 #raw("crates/mindtape/src/config/value_type/parse.rs"): `Shape::from_schema` refuses `$ref` and `$defs`, so a field's `type` has no way to point at a sibling `.json` file

```
$ mt check
error: .mindtape/config.toml:80:8: can't parse config: #/$ref: `$ref` is not in the subset; a value takes one shape, so write `type` and `properties` instead
```

`refuse_unknown` walks `STRUCTURAL` and `CARRIED`, and neither list holds `$ref` or `$defs`. The hint offers the union workaround, not the reference.

== TO-BE

- 🟢 `type = { "$ref" = "schemas/x-points.json" }` loads, and the file's schema decides the field's shape and constraints.
- 🟢 The reference resolves against the directory of the config file that declared the field, which `Sources::dir_of` already answers.
- 🟢 A `$ref` that names no file, or a file that is not JSON, fails the load under `tasks.fields.<name>.type`.

```
$ mt check
error: tasks/2026-11/score-the-backlog.typ:3: x-points: 0 is outside `type = { type = "integer", minimum = 1 }`
hint: [tasks.fields.x-points] declares it
```

== Changes

- `crates/mindtape/src/config/value_type/shape.rs`: a `Ref` variant, and the eight reads answering it.
- `crates/mindtape/src/config/value_type/parse.rs`: `$ref` and `$defs` in the subset, and the refusal of a reference the base cannot resolve.
- `crates/mindtape/src/config/schema_subset.rs`: `check`, `Walk`, `Place` and `escape` return, walking into each file a `$ref` names so a keyword inside one is refused too. `refuse-an-unsupported-keyword-with-its-workaround` removes them, because nothing recursed until this task lands.
- `crates/mindtape/src/config/schema_validator.rs`: `FieldValidators::build` compiling the raw schema a `Ref` carries.
- `crates/mindtape/src/config/value_type/tests_refusals.rs`: the reference cases.

== Out of scope

- The collector's `returns`. It reads the same `Shape`, and its own task owns the change.
- `oneOf` and `anyOf`. A reference names one schema, and the union stays a separate task.

== Dogfood

Not applicable: no config in the tree writes a `$ref` yet, so the fixture would be the only caller.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project points a field at the schema file it already keeps, rather than copying it into the config].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
