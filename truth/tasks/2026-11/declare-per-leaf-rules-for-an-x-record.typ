#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Declare per-leaf rules for an x- record",
  kind: "feat",
  priority: ice(
    impact: 6,
    confidence: 0.8,
    ease: 4,
  ),
  difficulty: 4,
  tags: ("mt", "tooling", "gating", "stateless"),
  assignee: "agent",
  status: proposed(2026, 11, 28),
)

== AS-IS

A record's leaves carry no rules. A declared shape checks a leaf's type and nothing else.

+ Declare `[tasks.fields.x-goals] type = { * = { effect = "string", reason = "string" } }`.
+ Write `effect: "hlps"` in a task.
+ 🔴 `mt check` passes: `effect` is a string, and the type says only that.
+ 🔴 The config refuses `values` on the record, because a record's values belong to its leaves, and there is no table for a leaf.
+ 🔴 A refusal spells out the record, not the leaf: `x-goals: takes a record`, with no position.

== TO-BE

- 🟢 A nested `[tasks.fields.x-goals.fields.product.fields.readable-tasks]` table carries `values`, `required` and `example` for one leaf.
- 🟢 `descriptors()` recurses into `ty` and yields one `Descriptor` per leaf, named by its path.
- 🟢 `mt check` refuses a bad leaf value, naming the path and the nearest allowed one.
- 🟢 A leaf's `required` reads the same `values-when` the record does.

```toml
[tasks.fields.x-goals]
type = { * = { effect = "string", reason = "string" } }

[tasks.fields.x-goals.fields.product.fields.readable-tasks]
values = ["helps", "hinders", "neutral"]
```

```
$ mt check
error: tasks/2026-11/build-the-merge-driver.typ:3: x-goals.product.readable-tasks.effect: `hlps` is not an allowed value
hint: did you mean helps?
```

== Changes

- `crates/mindtape/src/config/tasks.rs`: `FieldConfig.fields`, a `BTreeMap<String, FieldConfig>` read only when `ty` is a record or a map, and `validate_field_names` walking it so a leaf name that the type does not carry fails at load.
- `crates/mindtape/src/model/field_descriptor.rs`: `descriptors()` recurses, joining each leaf's name onto its parent's path. `Descriptor.name` and `Descriptor.ty` are already `Cow`, and a joined name fits both.
- `crates/mindtape/src/validate/mod.rs`: `check_field` reads a leaf through `fields::held`, which already walks a dotted path.
- `crates/mindtape/src/template/add_slots.rs`: `field_slot` renders a leaf's slot under its path.
- `schema/config.schema.json`: regenerated with `MINDTAPE_BLESS=1 cargo test -p mindtape schema_matches_golden`.
- `www/content/config.typ`: the extension-field section gains the nested table.

== Alternatives

- A rule with a Typst function per leaf: the project's own code for a rule the config could state, and no nearest-value hint.
- A flat `[tasks.fields."x-goals.product.effect"]` table: a second spelling of a path beside the dotted one the filter already uses.
- A `values` on the record that applies to every leaf: one rule for leaves that mean different things.

== Out of scope

- Writing a leaf. `write-a-record-leaf-with-mt-set.typ` owns it.
- A rule on a list leaf's element. `values` covers every element, as it does for a list field.
- A `default` on a leaf. `mt add` fills a whole field, not a leaf.

== Dogfood

The config holds `x-goals`'s `effect` to `["helps", "hinders", "neutral"]`, which `truth/goal-dsl.typ` already asserts at Typst compile time. The leaf makes the same rule visible to `mt check`, so a task written by hand fails too.

== Goals

+ #Helps(adopter, to: run-checks-at-the-write)[the write refuses a leaf's value, instead of reading it as a string that happens to be wrong].
+ #Helps(adopter, to: explain-itself)[the refusal spells out the path and the nearest allowed value].
+ #Helps(adopter, to: keep-the-engine-agnostic)[a leaf's rule is a config key, so Rust keeps one recursive descriptor instead of a checker per record].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, match-docs-to-code).
