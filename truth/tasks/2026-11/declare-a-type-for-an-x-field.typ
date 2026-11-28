#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Declare a type for an x- field",
  kind: "feat",
  priority: ice(
    impact: 7,
    confidence: 0.8,
    ease: 5,
  ),
  difficulty: 3,
  tags: ("mt", "tooling", "gating", "stateless"),
  assignee: "agent",
  status: proposed(2026, 11, 28),
)

== AS-IS

An `x-` field's type is whatever the task happened to write, so one slot holds a number, a string and a list at once.

+ Open `.mindtape/config.toml` and declare `[tasks.fields.x-points]` with no `values`.
+ Write `x-points: 3` in one task and `x-points: "three"` in another.
+ 🔴 `mt check` passes both: `Descriptor::breaches` returns no problem for a single-valued field with no allowed values, whatever the shape.
+ 🔴 `mt ls --json` shows `3` and `"three"` under one key, and nothing says which the project meant.
+ 🔴 `mt config show --resolved` prints the field's `values`, `required` and `multiple`, and no key says what it holds.
+ 🔴 A list takes the spelling `multiple = true`, a second vocabulary beside the `returns` type expression `[tasks.collectors]` already uses.

== TO-BE

- 🟢 `[tasks.fields.x-points] type = "number"` declares what the slot holds, in the same type expression a collector's `returns` uses.
- 🟢 `type = ["string"]` declares a list, and `type = { x = "number", y = "number" }` a record. `multiple` disappears, with no alias.
- 🟢 `mt check` refuses a value of the wrong type, naming the field, the type it wanted and the key that fixes it.
- 🟢 `mt config show --resolved` prints the type, and the generated schema offers the atoms to an editor.
- 🟢 The check reads a `date` by parsing its text, never by the `HVal` variant, so a warm load and a cold one agree.

```toml
[tasks.fields.x-points]
type = "number"
required = "!terminal"
example = "3"
```

```
$ mt check
error: tasks/2026-11/score-the-backlog.typ:3: x-points: takes a number, got "three"
hint: declare `type = "number"` in [tasks.fields.x-points]
```

== Changes

- `crates/mindtape/src/config/value_type.rs`: `ValueType::entry_type` (a list's element type, an atom itself, `None` for a record) and `ValueType::parse_text` (a `Str` read as an atom), both shared with the load check in leaf 2.
- `crates/mindtape/src/config/tasks.rs`: `FieldConfig.ty` as a `ValueType` defaulting to `"string"`, and `validate_field_names` refusing `type = "path"` on a field, a non-`string` `type` on `kind`, and a `multiple` key with a message naming `type = ["string"]`.
- `crates/mindtape/src/model/field_descriptor.rs`: `Descriptor.ty` as `Cow<'a, ValueType>` and `Descriptor.name` as `Cow<'a, str>`, both needed by the per-leaf rules a later task adds. `cardinality` reading `ty`. `breaches` refusing a wrong-typed value before the cardinality arm, with a hint that references the `type` key only for a `[tasks.fields]` descriptor. `example` and `default` rendering by `ty`.
- `crates/mindtape/src/template/add_slots.rs`: `field_slot` taking the slot kind from `ty` (`int` or `float` for `number`, `bool`, `date`, `list`), so a typed default and a typed caller value both reach the file as their own literal.
- `schema/config.schema.json`: regenerated with `MINDTAPE_BLESS=1 cargo test -p mindtape schema_matches_golden`.

== Alternatives

- Infer the type from the first value a project writes: the first task's mistake becomes the project's rule. A later task that disagrees then fails against a rule nobody declared.
- A Rust reader per type: five readers where one `from_extra` reads the declared type once.
- A five-name enum (`string`, `number`, `date`, `bool`, `list`): a second type vocabulary beside `returns`, and no way to say a record.
- Reuse `[tasks.priority]`'s `NumericField` for a numeric `x-` field: it carries bands, a framework and a scale, which is policy an `x-` field must not have.

== Out of scope

- Typed `values`, `default` and `example`. `accept-values-on-every-scalar-type.typ` owns them.
- The reader. `from_extra` and its call sites are `read-an-x-field-by-its-declared-type.typ`, so this leaf only refuses a wrong value.
- An open map type. `declare-a-map-type-for-an-x-field.typ` owns it.
- Converting an existing value when a project changes a field's type. `mt check` reports it and the author rewrites it.
- A `number` field's scale, bands or framework. That is `[tasks.priority]`'s machinery, and an `x-` field is a plain number.

== Dogfood

Not applicable: this repo's only `x-` field, `x-goals`, is a dict, and a dict is declarable only once the map type lands. The first adopter is a project that tracks a score, a machine or a customer.

== Goals

+ #Helps(adopter, to: keep-the-engine-agnostic)[a field's type is a config key, so Rust keeps one reader instead of a variant per field].
+ #Helps(adopter, to: run-checks-at-the-write)[the write refuses a wrong-typed value, instead of reading it as missing and reporting it later].
+ #Helps(adopter, to: explain-itself)[the refusal spells out the field, the type it wanted and the key that fixes it].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, match-docs-to-code).
