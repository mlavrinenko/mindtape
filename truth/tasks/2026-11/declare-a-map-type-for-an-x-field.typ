#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Declare a map type for an x- field",
  x-kind: "decision",
  priority: ice(
    impact: 6,
    confidence: 0.8,
    ease: 5,
  ),
  difficulty: 2,
  tags: ("mt", "tooling", "gating", "stateless"),
  assignee: "agent",
  status: done(
    2026,
    11,
    30,
  )[delivered by the JSON Schema rewrite: `additionalProperties` is the open map],
)

== AS-IS

A record type spells out every field, so an open map like `x-goals` has no declaration at all.

+ Declare `[tasks.fields.x-goals] type = { product = { readable-tasks = { effect = "string", reason = "string" } } }`.
+ 🔴 `ValueType::Record` stays closed: `accepts` requires `entries.len() == fields.len()`, so a task carrying a ninth goal breaches.
+ 🔴 Naming all eighteen entries means editing the config whenever a project adds a goal, and a forgotten one turns every task red.
+ 🔴 So `x-goals` stays undeclared, and `mt check` cannot police a leaf: `effect: "hlps"` passes.

== TO-BE

- 🟢 `type = { * = { effect = "string", reason = "string" } }` declares an open map: every entry has the same type.
- 🟢 `accepts` checks every entry against the value type, so a leaf of the wrong shape fails the check.
- 🟢 `ValueType::field` returns the map's value type for any key. A dotted read resolves without naming the key.
- 🟢 A map's value type may itself be a map, so `{ * = { * = "string" } }` declares this repo's own `x-goals`.
- 🟢 `x-goals` becomes declarable, so this repo's own field passes a check and can be a column.

```toml
[tasks.fields.x-goals]
type = { * = { effect = "string", reason = "string" } }
```

```
$ mt check
error: tasks/2026-11/build-the-merge-driver.typ:3: x-goals: takes a record, got "none"
```

== Changes

- `crates/mindtape/src/config/value_type.rs`: `ValueType::Map(Box<ValueType>)`, its `accepts` arm (every entry), its `field` arm (the value type for any key), its `describe` arm (`{ * = T }`), its `Deserialize` arm (a table whose only key is `*`), its `Serialize` arm and its `JsonSchema` arm.
- `crates/mindtape/src/model/field_descriptor.rs`: `breaches` reads a map as a record, and refuses a wrong-shaped entry.
- `crates/mindtape/src/config/tasks.rs`: `validate_field_names` refuses `values`, `default` and `example` on a map, as it does on a record.
- `crates/mindtape/src/model/fields.rs`: `from_extra` reads a map's entry by the value type, and `carries_path` accepts any key under a map.
- `crates/mindtape/src/model/writable.rs`, `writable_render.rs`, `writable_apply.rs`, `crates/mindtape/src/template/add_slots.rs`: the `shape_of`, `slot_kind` and `extra_hval` matches gain a `Map` arm, which refuses a write the same way a record does.
- `crates/mindtape/src/config/ls_columns.rs`: `entry_record` answers a map's value type. A map root then points at a leaf the way a record root does.
- `schema/config.schema.json`: regenerated with `MINDTAPE_BLESS=1 cargo test -p mindtape schema_matches_golden`.
- `www/content/config.typ`: the extension-field section gains the map spelling.

== Alternatives

- A closed record with every goal named: eighteen entries, and a new goal breaks every task until the config catches up.
- A `derived` collector per goal: a second declaration beside the field, and no validation of the field itself.
- A rule with a Typst function: works today, but it is the project's own code for a shape the config could state.

== Out of scope

- Per-leaf rules. `declare-per-leaf-rules-for-an-x-record.typ` owns `values` on a leaf.
- Writing a leaf. `write-a-record-leaf-with-mt-set.typ` owns it.
- A map whose value type differs per key. One value type per map, and that type may nest.

== Dogfood

`x-goals` becomes declarable: `type = { * = { * = "string" } }` covers both registries and every goal, and a new goal takes no config edit. The 728 tasks that carry it then pass a check that reads each leaf.

== Goals

+ #Helps(adopter, to: keep-the-engine-agnostic)[an open map is a config key, so Rust keeps one `accepts` arm instead of a field per goal].
+ #Helps(adopter, to: run-checks-at-the-write)[`mt check` refuses a leaf of the wrong shape, instead of reading it as missing].
+ #Helps(adopter, to: adopt-in-one-line)[a pack carries the map type and a project adopts it with one extends line].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
