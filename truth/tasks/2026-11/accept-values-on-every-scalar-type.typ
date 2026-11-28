#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Accept values on every scalar type",
  kind: "feat",
  priority: ice(
    impact: 6,
    confidence: 0.8,
    ease: 5,
  ),
  difficulty: 3,
  tags: ("mt", "tooling", "gating", "stateless"),
  assignee: "agent",
  status: proposed(2026, 11, 28),
)

== AS-IS

A `values` entry is a string, so a typed field's allowed values take text form and compare as text.

+ Declare `[tasks.fields.x-points] type = "number"` with `values = [1, 2]`.
+ 🔴 Config load refuses it: `FieldConfig.values` is `Vec<String>`, so a number is not a value.
+ Write `values = ["1", "2"]` instead, and `values = ["three"]` beside it.
+ 🔴 `values = ["three"]` loads, and then every task breaches with a did-you-mean of `three`: the load check never compares an entry against the field's type.
+ 🔴 `values = ["3.0"]` loads and returns an empty result, because a task holding `3` renders `"3"` and the entry renders `"3.0"`.
+ 🔴 `mt add` offers the field as `kind: "int"` with the values in the prompt, because `SlotKind::Choice` quotes and a `number` choice would write `"3"`.

== TO-BE

- 🟢 `values`, `default` and `example` take the literal the field's type spells: `values = [1, 2]` for a `number`, `[true]` for a `bool`, `["2026-01-01"]` for a `date`, `["alpha"]` for a `string` or a `["string"]`.
- 🟢 Config load refuses a `values` entry that does not parse as the field's type, naming the entry and the type.
- 🟢 The comparison is canonical: `values = ["3.0"]` on a `number` field matches a task holding `3`, and `["2026-1-1"]` on a `date` matches `on(2026, 1, 1)`.
- 🟢 A list field's `values` covers every element, and the comparison reads a duplicate canonically, so `(3, 3.0)` is one entry twice.
- 🟢 `mt add` offers a non-string field with `values` as its scalar kind, and `mt check` enforces them.

```toml
[tasks.fields.x-points]
type = "number"
values = [1, 2, 3]

[tasks.fields.x-owners]
type = ["string"]
values = ["max", "sam"]
```

```
$ mt check
error: tasks/2026-11/score-the-backlog.typ:3: x-points: `4` is not an allowed value
hint: use one of: 1, 2, 3
```

== Changes

- `crates/mindtape/src/config/tasks.rs`: `FieldLiteral`, an untagged `Str | Int | Float | Bool` with `to_hval`, `Deserialize`, `Serialize` and no text accessor. `FieldConfig.values` and `default` as `FieldLiteral`. `FieldExample` as `FieldLiteral`, dropping `Eq`. `expand_dict_refs` expanding a `Str("@<dict>")` entry. `expand_list` splitting from the string form with a canonical dedup key. `validate_field_names` refusing an entry whose `canonical_text` is `None`, and `values`, `default` or `example` on a record.
- `crates/mindtape/src/model/field_descriptor.rs`: `canonical_text(ty, literal)` as the one normalization, descending through `entry_type`. `Descriptor.allowed` as `Cow<'a, [String]>`. `Descriptor.default` as `Option<FieldLiteral>`. `breaches` checking `values` for every type. `list_breaches` rewritten for a typed list with a canonical distinct check.
- `crates/mindtape/src/template/add_slots.rs`: `field_slot` keeping `choice` for a string field and using the scalar kind with the values in the prompt for any other, and `choice_edits` returning `None` for a non-string field.
- `crates/mindtape/src/config/schema.rs`: the manual `JsonSchema` for `FieldLiteral`, because schemars cannot read a custom deserializer.
- `schema/config.schema.json`: regenerated with `MINDTAPE_BLESS=1 cargo test -p mindtape schema_matches_golden`.

== Alternatives

- Keep `Vec<String>` and compare text: `values = ["3.0"]` on a `number` field would pass the load check and then breach every task with a did-you-mean of `3.0`.
- Refuse `values` on a non-string type: a closed set of numbers is a real rule, and refusing it sends the project to a rule for something the config could state.
- A `FieldLiteral` per type: five enums where one untagged literal does.

== Out of scope

- A typed choice slot. `offer-a-typed-choice-slot.typ` owns it, and it must undo the prompt-carrying values here.
- `values` on a record. A record's values belong to its leaves.
- A range or a bound. `values` names values, not bounds.

== Dogfood

Not applicable: this repo's only `x-` field is a dict, and a dict takes no `values`. The first adopter is a project whose own field is a small closed set of numbers.

== Goals

+ #Helps(adopter, to: run-checks-at-the-write)[`mt check` refuses a value outside the set, and config load refuses a set entry that cannot be one].
+ #Helps(adopter, to: explain-itself)[the refusal lists the values the field accepts, in the field's own type].
+ #Helps(adopter, to: keep-the-engine-agnostic)[one literal type and one normalization cover every field type, so Rust keeps one list for every type].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, match-docs-to-code).
