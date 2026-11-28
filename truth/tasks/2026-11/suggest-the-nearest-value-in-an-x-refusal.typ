#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Suggest the nearest value in an x- refusal",
  kind: "dev",
  priority: ice(
    impact: 5,
    confidence: 0.9,
    ease: 8,
  ),
  difficulty: 2,
  tags: ("mt", "tooling", "stateless"),
  assignee: "agent",
  status: proposed(2026, 11, 28),
)

== AS-IS

An `x-` field's refusal says only that the value is wrong, while a bad tag spells out the nearest one.

+ Declare `[tasks.fields.x-machine]` with `values = ["alpha", "beta"]`.
+ Write `x-machine: "alpa"` in a task.
+ 🔴 `mt check` says `` `alpa` is not an allowed value `` and stops: `Descriptor.hint` is `false` for every `[tasks.fields]` entry.
+ 🔴 A bad tag says `` `alpa` is not an allowed tag ``, then `hint: did you mean alpha?` and `hint: use one of: alpha, beta`, because `tags` sets `hint: true`.
+ 🔴 Every field's values read as "value", so `x-machine` and `kind` give the same sentence.

== TO-BE

- 🟢 A refused `x-` value names the nearest allowed one, the way a bad tag already does.
- 🟢 `[tasks.fields.x-machine] noun = "machine"` names what the values are, so the message reads "`alpa` is not an allowed machine".
- 🟢 `kind` takes the same `noun` key, because it shares `[tasks.fields]`.
- 🟢 The hint respects `values-when`, so a task the field does not apply to gets neither a refusal nor a hint.
- 🟢 The nearest match is best-effort: a far miss prints only `hint: use one of: …`, as a tag's does.

```toml
[tasks.fields.x-machine]
values = ["alpha", "beta"]
noun = "machine"
```

```
$ mt check
error: tasks/2026-11/build-the-merge-driver.typ:3: x-machine: `alpa` is not an allowed machine
hint: did you mean alpha?
hint: use one of: alpha, beta
```

== Changes

- `crates/mindtape/src/model/field_descriptor.rs`: `hint` becomes `!allowed.is_empty()` for a `[tasks.fields]` entry, and `noun` becomes `&'a str` reading `FieldConfig.noun`.
- `crates/mindtape/src/config/tasks.rs`: `FieldConfig.noun`, with a manual `Default` impl returning `"value"` so a programmatically built config reads the same as a parsed one. Its doc comment is the schema description, because `FieldConfig` derives `JsonSchema`.
- `schema/config.schema.json`: regenerated with `MINDTAPE_BLESS=1 cargo test -p mindtape schema_matches_golden`.

== Out of scope

- `assignee` and `tags`. Each has its own table and its own noun, and neither is an `x-` field.
- A hint on a wrong-typed value. That refusal spells out the type it wanted, and a nearest value would be a different field's.
- A hint on a missing required field. There is no value to be near.
- `mt add`'s slot refusal. `FillError::BadChoice` already lists the choices, and `reach-an-x-field-from-mt-add.typ` owns that path.

== Dogfood

This repo's `[tasks.fields.kind]` is the first dogfood: the leaf flips its `hint` from `false` to `true`, so `mt check` on `kind: "feta"` gains `hint: did you mean feat?`.

== Goals

+ #Helps(adopter, to: explain-itself)[a refusal spells out the nearest allowed value instead of only saying the one given is wrong].
+ #Helps(adopter, to: keep-the-engine-agnostic)[the noun a message uses is a config key, not a Rust string per field].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, match-docs-to-code).
