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
error: .mindtape/config.toml:12: tasks.fields.x-machine: unknown field `examples`
```

== Environment

- `mt` built from `main` at `5b49d4aa`, on Linux.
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

- `crates/mindtape/src/config/tasks.rs`: `example` becomes `examples`, a list.
- `crates/mindtape/src/template/add_slots.rs`: the slot reads the first entry.
- `crates/mindtape/src/config/schema.rs` and `schema/config.schema.json`: the key moves.
- `crates/mindtape-cli/src/cmd/schema/registry.rs`: `config-show` to v3.
- `.mindtape/config.toml:125,134,258`, `packs/ice.toml:20`, `packs/tasks.toml:82`: the five sites. Only the last is a `FieldConfig`.

== Out of scope

- `[moscow.inputs.*] example`. A framework input, not a field.
- `default`. It stays a single value, because `mt add` fills one.

== Dogfood

This repo writes `example` on its own `[tasks.fields.*]` tables, so `mt check` proves the rename on the config it carries.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project writes the standard annotation, not a `mt` one beside it].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
