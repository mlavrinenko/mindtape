#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Carry a $ref in a field type",
  kind: "feat",
  priority: ice(
    impact: 4,
    confidence: 0.8,
    ease: 4,
  ),
  difficulty: 4,
  tags: ("stateless",),
  assignee: "agent",
  status: proposed(2026, 11, 30),
)

== AS-IS

A field's `type` cannot point at another schema.

+ Declare `[tasks.fields.x-points] type = { "$ref" = "schemas/x-points.json" }`.
+ 🔴 `parse.rs::refuse_unknown` refuses `$ref` at every position, so the validator never sees one.
+ `Shape` has three variants, `Atom`, `List` and `Record`, and none of them carries a reference.

```
$ mt check
error: .mindtape/config.toml:20:8: can't parse config: #/$ref: `$ref` is not in the subset; write `type` and `properties` until `carry-a-ref-in-a-field-type` lands
```

== TO-BE

- 🟢 `Shape` gains `Ref(Box<Shape>, String)`, the resolved shape and the `$ref` text.
- 🟢 `is_scalar`, `field`, `entry_type`, `parse_text`, `accepts` and `constraints` delegate to the resolved shape. `describe` prints the `$ref` form, and `to_schema` emits it.
- 🟢 `type = { "$ref" = "schemas/x-points.json" }` loads, and the file's schema sets the field's shape and constraints.
- 🟢 The reference resolves against the directory of the config file that declared the field, transitively, and a cycle fails the load.
- 🟢 `mt` refuses a keyword beside `$ref`, with a hint naming `20m`.
- 🟢 A `$ref` that points at a missing file, or at a file that isn't JSON, fails the load under `tasks.fields.<name>.type`.

```
$ mt check
error: tasks/2026-11/score-the-backlog.typ:3: x-points: 0 is outside `type = { type = "integer", minimum = 1 }`
hint: [tasks.fields.x-points] declares it
```

== Changes

- `crates/mindtape/src/config/value_type/shape.rs`: `Ref(Box<Shape>, String)`, and the eight reads. Six delegate, `describe` prints the `$ref` form.
- `crates/mindtape/src/config/value_type/parse.rs`: `$ref` in the subset, the resolution against the base, the cycle refusal, the refusal of a keyword beside `$ref`, and `to_schema` emitting the `$ref` form.
- `crates/mindtape/src/config/schema_subset.rs`: `$ref` leaves `REFUSED` and joins `ALLOWED`. `load_refs` already reads every file a `$ref` names, transitively and with a cycle guard, so it doesn't need a change beyond the two keyword lists.
- `crates/mindtape/src/config/schema_validator.rs`: `FieldValidators::build` compiles the raw schema a `Ref` carries.
- `crates/mindtape/src/config/value_type/tests_refusals.rs`: the reference cases, the cycle, and the sibling keyword.
- `CHANGELOG.md`: one `[Unreleased] / Added` entry.

== Alternatives

- Resolve at parse time and inline the shape, with no variant. Rejected: `to_schema` loses the `$ref`, so `mt config show --resolved` prints an expanded shape the author never wrote and the config stops round-tripping.
- `Ref` as a leaf, with the reads answering it partially. Rejected: that is the reason `20m` is its own task, and it would make `is_scalar` neither true nor false.
- `Ref` carrying the raw `Value` alone, resolved on every read. Rejected: resolution would run per task per check, and a cycle would surface as a hang rather than a load error.

== Out of scope

- `oneOf` and `anyOf`. `20m` owns the union, and this task lands after it because both add a `Shape` variant and both touch the eight reads.
- The collector's `returns`. It reads the same `Shape`, and its own task owns the change.

== Dogfood

Not applicable: no config in the tree writes a `$ref`.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project points at a schema file instead of copying it into the config].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
