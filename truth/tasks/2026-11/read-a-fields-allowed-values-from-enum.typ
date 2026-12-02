#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Read a field's allowed values from enum",
  x-kind: "fix",
  priority: ice(
    impact: 4,
    confidence: 0.9,
    ease: 6,
  ),
  difficulty: 3,
  tags: ("stateless",),
  assignee: "agent",
  status: done(
    2026,
    11,
    30,
  )[forced past failing gate: "mmz --is-fresh --tag gate"],
)

== AS-IS

A field's allowed values sit in a key beside `type`, not inside the schema.

+ Declare `[tasks.fields.x-machine] type = "string"` and `values = ["alpa", "beta"]`.
+ 🔴 The config states one fact twice. `type` is a JSON Schema, and JSON Schema already spells an allowed set as `enum`.
+ `Shape` carries `enum` in `Constraints`, and the eight reads never look at it. Only the validator enforces it, and its message loses the field's `noun`.

```
$ mt config show --resolved
[tasks.fields.x-machine]
type = "string"
values = ["alpa", "beta"]
```

== Environment

- `mt` built from `main` at `c01cf7d6`, on Linux.
- A scratch project declaring `[tasks.fields.x-machine] type = "string"` and `values = ["alpa", "beta"]`.

== TO-BE

- 🟢 `type = { type = "string", enum = ["alpa", "beta"] }` is the one spelling.
- 🟢 `Descriptor::allowed` reads `enum` through `Constraints::enum_literals`. The refusal then keeps the field's `noun`.
- 🟢 An `@dict` entry expands into `enum` at load.
- 🟢 `noun` and `values-when` stay as sibling keys, because neither describes a type.
- 🟢 `mt` refuses `values` with a hint naming `enum`.

```
$ mt config show --resolved
[tasks.fields.x-machine]
type = { type = "string", enum = ["alpa", "beta"] }
```

== Changes

- `crates/mindtape/src/config/tasks.rs`: `values` leaves `FieldConfig`, and a serde-only `values` field carries the refusal, as `multiple` does at `tasks.rs:215-220`.
- `crates/mindtape/src/config/value_type/shape.rs`: `constraints_mut`, so `expand_dict_refs` writes `enum`, and `enum_literals`, which builds `FieldLiteral` from the `Value`s `enum` holds. `constraints()` at `shape.rs:230` is `&Constraints`, and `insert` at `shape.rs:35` is `&mut`.
- `crates/mindtape/src/model/field_descriptor.rs`: `allowed` reads `enum`.
- `crates/mindtape/src/config/field_names.rs`: `literals()` at `field_names.rs:167` reads `enum` and returns owned `FieldLiteral`, because `enum` holds `serde_json::Value` and `literals()` returns `&FieldLiteral` today.
- `crates/mindtape/src/packs/tasks.toml:80`: the pack's `[tasks.fields.kind] values` becomes `enum`.

== Out of scope

- `[dicts.*] values`. A dictionary's own list, not a field's. `examples/api-service:115,121,131` are all three of these.
- `values-when`. It selects tasks, and it stays a sibling key.
- `example` to `examples`. `rename-a-fields-example-to-examples` owns it.
- A union of shapes. `20m` owns `oneOf`.
- The `config-show` version bump and the example sites. `move-the-values-key-in-the-config-schema` owns them, and it lands in the same commit.

== Dogfood

The pack `mindtape:tasks` carries `[tasks.fields.kind] values` at `packs/tasks.toml:80`, so `mt check` proves the rename on the config this repo extends.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project writes the standard keyword, not a `mt` one beside it].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
