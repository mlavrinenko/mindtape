#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Compile a field's JSON Schema into a validator",
  kind: "feat",
  priority: ice(
    impact: 5,
    confidence: 0.8,
    ease: 5,
  ),
  difficulty: 3,
  tags: ("stateless",),
  assignee: "agent",
  status: proposed(2026, 11, 29),
)

== AS-IS

A field's `type` and a collector's `returns` have no validator, so nothing checks a value against the schema they spell.

+ Declare `[tasks.fields.x-points] type = { type = "integer", minimum = 1 }`.
+ 🔴 `mt check` accepts `x-points: 0`, because no compiled validator exists to refuse it.

== TO-BE

- 🟢 `crates/mindtape/src/config/schema_validator.rs` compiles a schema into an opaque `SchemaValidator` that answers `accepts`.
- 🟢 A `$ref` resolves against the config file's directory through a percent-encoded `file://` base URI, so a path with a space works.
- 🟢 `compile` reads every `$ref` file once before the validator compiles, so a missing file is a `Problem` naming the path rather than a validator error.
- 🟢 `compile` asserts `format`, so `type = "date"` refuses `"not-a-date"`.

```
$ mt check
error: tasks/2026-11/score-the-backlog.typ:3: x-points: 0 is less than the minimum of 1
```

== Changes

- `crates/mindtape/src/config/schema_subset.rs`: the keyword allowlist, the refusal walk, the `$ref` recursion and the one file reader.
- `crates/mindtape/src/config/schema_subset_tests.rs`: the allowlist, the `oneOf` workaround, the file recursion, a missing file and a reference cycle.
- `crates/mindtape/src/config/schema_validator.rs`: `compile`, the percent-encoded base URI, the pre-flight read and the `Registry`.
- `crates/mindtape/Cargo.toml`: `jsonschema` with `default-features = false, features = ["resolve-file"]`.
- `crates/mindtape/src/config/mod.rs`: the two module declarations.

== Alternatives

- `validator_for` with no base URI: it resolves a `$ref` against `json-schema:///`, so a file reference never resolves.
- Letting `resolve-file` read the file at compile time: the subset walk and the validator could then see two different files. A path with a space also fails there, because the retriever does not percent-decode.
- A `OnceLock` on the declared type: it breaks the `Eq` and `Clone` derives the descriptor needs.

== Out of scope

- The side table keyed by field name. A later task builds it once per config load.
- `value_type.rs` and its eight reads. A sibling task rewrites that module.
- The config schema and the docs. They land with the keys.

== Dogfood

Not applicable: no config in the tree writes `type` yet, so the validator has no caller until the side table lands.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project declares a constraint with the standard keyword, and `mt` enforces it].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
