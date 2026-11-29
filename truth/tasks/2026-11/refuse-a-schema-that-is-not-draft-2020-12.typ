#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Refuse a $schema that is not draft 2020-12",
  kind: "fix",
  priority: ice(
    impact: 3,
    confidence: 0.9,
    ease: 8,
  ),
  difficulty: 2,
  tags: ("stateless", "gating"),
  assignee: "agent",
  status: proposed(2026, 11, 30),
)

== AS-IS

A `$schema` keyword reaches the validator unchecked.

+ Declare `[tasks.fields.x-a] type = { "$schema" = "http://json-schema.org/draft-07/schema#", type = "string" }`.
+ 🔴 `mt check` passes. The validator reads draft-07 and never says the subset follows 2020-12.
+ 🔴 An unknown URL draws the library's own message, with no hint and no Mindtape problem.

```
$ mt check
ok: 1 task
```

== Environment

- `mt` built from `main` at `c01cf7d6`, on Linux, with no network.
- A scratch project declaring `[tasks.fields.x-a] type = { "$schema" = "http://json-schema.org/draft-07/schema#", type = "string" }`.

== TO-BE

- 🟢 `walk` refuses a `$schema` that is not `https://json-schema.org/draft/2020-12/schema`, with a hint naming it.
- 🟢 An unknown URL draws the same refusal, so no library message reaches the user.

```
$ mt check
error: .mindtape/config.toml:2: tasks.fields.x-a.type: `$schema` names draft-07
hint: write `$schema = "https://json-schema.org/draft/2020-12/schema"`, or drop the key
```

== Changes

- `crates/mindtape/src/config/value_type/parse.rs`: `walk` reads `$schema` before `carry` and refuses any value but the 2020-12 URI. `$schema` rides in `CARRIED` at `parse.rs:39`, so `walk` sees it before the validator does.
- `crates/mindtape/src/config/value_type/tests_refusals.rs`: the draft-07 case and the unknown-URL case.
- `CHANGELOG.md`: one `[Unreleased] / Fixed` entry.

== Out of scope

- `$ref` and `$defs`. `carry-a-ref-in-a-field-type` owns them.
- Shipping another draft's meta-schema. The subset follows 2020-12.
- A network fetch. `jsonschema` builds with `default-features = false, features = ["resolve-file"]` at `crates/mindtape/Cargo.toml:86-88`, so no keyword reaches the network today.

== Dogfood

Not applicable: no config in the tree writes `$schema`. The gate is the caller, because it runs with no network.

== Goals

+ #Helps(adopter, to: keep-plain-files)[a schema resolves from the binary, not from a fetch].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, explain-itself, keep-changes-safe, match-docs-to-code).
