#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Rename a field's example to examples",
  kind: "fix",
  priority: ice(
    impact: 3,
    confidence: 0.9,
    ease: 7,
  ),
  difficulty: 2,
  tags: ("stateless",),
  assignee: "agent",
  status: proposed(2026, 11, 30),
)

== AS-IS

A field's example value sits under a singular key, and JSON Schema spells it plural.

+ Declare `[tasks.fields.x-machine] example = "alpa"`.
+ 🔴 The key is `example`, and JSON Schema's annotation is `examples`, an array.
+ A project that knows JSON Schema writes `examples` and gets a refusal for a key the standard defines.

```
$ mt check
error: .mindtape/config.toml:21:1: can't parse config: unknown field `examples`, expected one of `type`, `values`, `noun`, `default`, `required`, `values-when`, `multiple`, `example`
```

== Environment

- `mt` built from `main` at `1a2446ad`, on Linux.
- A scratch project declaring `[tasks.fields.x-machine] examples = ["alpa"]`.

== TO-BE

- 🟢 `examples = ["alpa"]` is the one spelling.
- 🟢 `mt` refuses `example` with a hint naming `examples`.
- 🟢 `mt check` still files a spliced slot with the first example.

```
$ mt check
error: .mindtape/config.toml:12: tasks.fields.x-machine: `example` is not a key
hint: write `examples = ["alpa"]`
```

== Changes

- `crates/mindtape/src/config/tasks.rs`: `example` becomes `examples`, a `Vec<FieldLiteral>`, and `FieldExample` goes.
- `crates/mindtape/src/config/tasks.rs`: a serde-only `example` field carries the refusal, as `multiple` does.
- `crates/mindtape/src/config/field_names.rs`: `literals()` reads `examples`.
- `crates/mindtape/src/model/field_descriptor.rs`: `example` reads the first entry.
- `crates/mindtape/src/config/schema.rs` and `schema/config.schema.json`: the key moves.
- `crates/mindtape-cli/src/cmd/schema/registry.rs`: `config-show` to v4, since `read-a-fields-allowed-values-from-enum` took v3.
- `crates/mindtape/src/packs/tasks.toml`: the `kind` field's `example`.
- `www/content/config.typ`: the `example` text.

== Out of scope

- `[tasks.priority]`, `[tasks.difficulty]`, `[tasks.estimate]` and `[tasks.assignee]`. Each `example` fills one value, so it stays singular. The sites are `.mindtape/config.toml:125,134,258` and `crates/mindtape/src/packs/ice.toml:20`.
- `default`. It stays a single value, because `mt add` fills one.

== Dogfood

The pack `mindtape:tasks` carries `[tasks.fields.kind] example`, so `mt check` proves the rename on the config this repo extends.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project writes the standard annotation, not a `mt` one beside it].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
