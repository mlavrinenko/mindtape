#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Give a boolean its own value",
  x-kind: "refactor",
  priority: ice(
    impact: 3,
    confidence: 0.95,
    ease: 8,
  ),
  difficulty: 2,
  tags: ("mt", "stateless"),
  x-assignee: "agent",
  status: done(2026, 12, 11),
)

== AS-IS

A field declared `type = "boolean"` reads as the text `"true"` or `"false"`.

+ 🔴 `crates/mindtape/src/model/fields.rs:421` sends a harvested boolean through `FieldValue::Str`, so a declared boolean field, a dictionary property and a boolean collector all carry text.
+ 🔴 `x-approved == true` matches because the literal `true` is also read as text. The comparison never reads a boolean.
+ 🔴 `--sort x-approved` orders the words, and a display rule's `when = "value == true"` compares two strings.

```
$ mt ls 'x-approved == true'
SLUG#  TITLE      FILE
0b0    Probe one  tasks/a.typ

$ mt ls 'x-approved == "true"'
SLUG#  TITLE      FILE
0b0    Probe one  tasks/a.typ
```

== TO-BE

- 🟢 A boolean field carries a boolean. A comparison reads `true` and `false` as values.
- 🟢 False orders before true, so `x-approved` sorts and `x-approved > false` reads "set".
- 🟢 A display rule's `when` reads the same boolean value and compares it with `true` or `false`.
- 🟢 A literal reads as the field's type, the rule a `number` field follows for `"3"`, so `x-approved == "true"` matches.
- 🟢 A word that spells neither is incomparable to a boolean, so only `!=` holds, the rule a missing value follows.
- 🟢 `--json` still carries `true`, and a table cell reads `true` or `false`.
- 🟢 `--sort` and the default order keep their behavior for every other shape.

```toml
[tasks.fields.x-approved]
type = "boolean"
display = [
  { when = "value == true", value = "READY", color = "green" },
  { when = "value == false", value = "BLOCKED", color = "red" },
]
```

```
$ mt ls --columns x-approved
APPROVED
READY
BLOCKED
```

== Changes

- `crates/mindtape/src/model/fields.rs`: `FieldValue::Bool`, `from_hval` and `atom_value` keep a boolean.
- `crates/mindtape/src/filter/compare.rs`: a boolean compares with `true` and `false`, and orders false before true.
- `crates/mindtape/src/sort.rs`: two booleans order false before true, and the joined text of a boolean is the word it spells.
- `crates/mindtape-cli/src/render/extra.rs`: a boolean cell reads the word it spells.
- `crates/mindtape/src/filter/predicates.rs`, `filter/prefix.rs`, `filter/strings.rs`: every value match reads a boolean, and a text-only call refuses one by name.
- `crates/mindtape/src/config/display.rs`, `model/dict_field.rs`, `model/field_descriptor.rs`: a literal, a dictionary property and a canonical entry keep the boolean value.
- `crates/mindtape/src/model/fields_tests.rs`, `filter/extras_tests.rs`, `config/display_tests.rs`, `sort_compare_tests_comparators.rs`, `crates/mindtape-cli/src/render/extra_tests.rs`: the value, the comparisons, the rule, the order and the cell.
- `www/content/filters.typ`, `skills/mindtape/references/filters.md`, `CHANGELOG.md`: the rule a boolean compares by.

== Alternatives

- Refuse `x-approved == "true"` because a boolean is not text. A `number` field already reads `"3"` as a value, so one rule for every typed field beats a boolean-only exception.
- Keep the text value and add a second flag beside it. Two spellings of one value in the same struct invite the comparison to read the wrong one.
- Sort a boolean by its spelling. It asks the sort to read text from a typed value, and the next reader has to check which arm wins.

== Out of scope

- A boolean in a function's argument position: `all(...)`, a callback and `to_task`. A collector that `returns = "boolean"` reads one once that step lands.
- Retiring `has_link` for `any(links, …)`.

== Dogfood

Every boolean field, dictionary property and collector value reads the same way, so a project's `ready` collector carries a boolean its display rules compare with `true`.

== Goals

+ #Helps(adopter, to: read-tasks-at-a-glance)[a rule turns a boolean into a word and a color, and a column never shows a quoted spelling].
+ #Helps(maintainer, to: match-docs-to-code)[the filter page, the skill reference and the changelog state the same comparison rule].
+ #Neutral(guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, break-rather-than-hoard).
