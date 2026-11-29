#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Read a field's allowed values from enum",
  kind: "fix",
  priority: ice(
    impact: 4,
    confidence: 0.9,
    ease: 6,
  ),
  difficulty: 3,
  tags: ("stateless",),
  assignee: "agent",
  status: proposed(2026, 11, 30),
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

- `mt` built from `main` at `5b49d4aa`, on Linux.
- A scratch project declaring `[tasks.fields.x-machine] type = "string"` and `values = ["alpa", "beta"]`.

== TO-BE

- 🟢 `type = { type = "string", enum = ["alpa", "beta"] }` is the one spelling.
- 🟢 `Descriptor::allowed` reads `enum` from the shape. The refusal then keeps the field's `noun`.
- 🟢 An `@dict` entry expands into `enum` at load.
- 🟢 `noun` and `values-when` stay as sibling keys, because neither describes a type.
- 🟢 `mt` refuses `values` with a hint naming `enum`.

```
$ mt check
error: .mindtape/config.toml:12: tasks.fields.x-machine: `values` is not a key
hint: write `type = { type = "string", enum = ["alpa", "beta"] }`
```

== Changes

- `crates/mindtape/src/config/tasks.rs`: `values` leaves `FieldConfig`, and `expand_list` writes the expanded set into the shape's `enum`.
- `crates/mindtape/src/model/field_descriptor.rs`: `allowed` reads `enum` from the shape.
- `crates/mindtape/src/config/field_names.rs`: the `values` arm becomes `enum`.
- `crates/mindtape/src/config/schema.rs` and `schema/config.schema.json`: the key moves.
- `crates/mindtape-cli/src/cmd/schema/registry.rs`: `config-show` to v3.
- `examples/api-service:121`, `examples/named-sets:38,41`, `examples/rules:45`: the four sites.

== Out of scope

- `[dicts.*] values`. A dictionary's own list, not a field's.
- `values-when`. It selects tasks, and it stays a sibling key.
- `example` to `examples`. Its own task.
- A union of shapes. `20m` owns `oneOf`.

== Dogfood

Not applicable: this repo's own `values` keys are all `[dicts.*]`, and it doesn't declare a field with an allowed set. The examples carry the four sites.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project writes the standard keyword, not a `mt` one beside it].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
