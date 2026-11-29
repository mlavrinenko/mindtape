#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Inline the draft-2020-12 meta-schema under $defs",
  kind: "fix",
  priority: ice(
    impact: 4,
    confidence: 0.8,
    ease: 4,
  ),
  difficulty: 4,
  tags: ("stateless", "gating"),
  assignee: "agent",
  status: proposed(2026, 11, 30),
)

== AS-IS

A `$schema` keyword sends the validator to the network.

+ Declare `[tasks.fields.x-a] type = { "$schema" = "https://json-schema.org/draft/2020-12/schema", type = "string" }`.
+ 🔴 The validator resolves the meta-schema over HTTP, and the gate runs with no network.

```
$ mt check
error: tasks/2026-11/score-the-backlog.typ:3: x-a: the validator could not resolve https://json-schema.org/draft/2020-12/schema
```

== Environment

- `mt` built from `main` at `5b49d4aa`, on Linux, with no network.

== TO-BE

- 🟢 The draft-2020-12 meta-schema ships in the binary under `$defs`.
- 🟢 Every internal `$ref` points at a local `#/$defs/…` pointer, so no keyword reaches the network.
- 🟢 A `$schema` naming another draft is refused with a hint naming 2020-12.

```
$ mt check
ok: 1170 tasks
```

== Changes

- `crates/mindtape/src/config/schema_meta.rs`: the inlined document, with every `https://json-schema.org/…` pointer rewritten to `#/$defs/…`.
- `crates/mindtape/src/config/schema_validator.rs`: the meta-schema is registered before `compile` builds the validator.
- `crates/mindtape/src/config/schema_validator_tests.rs`: a test that compiles with the network unavailable.

== Out of scope

- Another draft. 2020-12 is the one the subset follows.
- A `$schema` a project points at a file. `brq` owns a `$ref` to a file.

== Dogfood

Not applicable: no config in the tree writes `$schema`. The gate is the caller, because it runs with no network.

== Goals

+ #Helps(adopter, to: keep-plain-files)[a schema resolves from the binary, not from a fetch].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, explain-itself, keep-changes-safe, match-docs-to-code).
