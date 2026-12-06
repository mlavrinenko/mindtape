#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Let a declared field carry a display",
  x-kind: "feat",
  priority: ice(
    impact: 4,
    confidence: 0.9,
    ease: 4,
  ),
  x-difficulty: 5,
  tags: ("mt", "stateful"),
  x-assignee: "agent",
  status: done(2026, 12, 6),
)

== AS-IS

A declared field renders its raw value, with no label and no color.

+ 🔴 `crates/mindtape/src/config/tasks.rs:194` `FieldConfig` has no `display` key.
+ 🔴 `crates/mindtape-cli/src/render/extra.rs:29` `cell` returns the raw value with `glyph: None, color: None`.
+ 🔴 `crates/mindtape/src/config/semantic.rs:45` validates `required` and `values-when`, not a display expression.

```
$ mt ls --columns title,x-difficulty
TITLE                    X-DIFFICULTY
Cut the login redirect   2
```

== TO-BE

- 🟢 `display` is a list of rules, first match wins.
- 🟢 `when` reads `value`. An absent `when` matches every value.
- 🟢 `value` replaces the cell text, and `color` colors it.
- 🟢 The raw value still backs a filter, a sort, `--json` and CSV.
- 🟢 `nonempty()` and `contested()` read the raw value.
- 🟢 A dotted path renders by its type. The root column carries the rules.
- 🟢 A malformed `when`, a name other than `value`, or a function call is a config error.
- 🟢 A missing value matches no rule.
- 🟢 `mt config show --resolved` prints the rules, and the schema carries them.

```toml
[tasks.fields.x-difficulty]
type = { type = "integer", minimum = 0, maximum = 9 }
display = [
  { when = "value < 3", value = "🟢 junior", color = "green" },
  { when = "value < 6", value = "🔵 mid", color = "cyan" },
  { when = "value < 9", value = "🟡 senior", color = "yellow" },
  { value = "🔴 staff", color = "red" },
]
```

== Changes

- `crates/mindtape/src/config/display.rs`: add `DisplayRule` and `Display`, the `value`-only expression walk (two numbers compare numerically, otherwise text compares lexicographically), and `resolve`.
- `crates/mindtape/src/config/tasks.rs`: add `display: Vec<DisplayRule>` to `FieldConfig`.
- `crates/mindtape/src/config/semantic.rs`: call `validate_display`.
- `crates/mindtape/src/config/mod.rs`: declare the module and re-export the types.
- `schema/config.schema.json`: regenerate with `mt schema --write`.

== Alternatives

- `label = "junior"` plus `glyph` and `color`: a fixed label cannot derive from the value, and a glyph is a second spelling of the same text.
- `scale = { anchors = [...] }`: only a number has anchors, and the key says nothing about a string or a date.
- A `value = { ... }` formula: deferred until a project needs a derived value. A string replacement covers the label case.

== Rollback

Revert the commit. `display` becomes an unknown key, and a config that wrote it fails to load. A table cell returns to the raw value. A task file doesn't change.

== Out of scope

- A formula in `value`. A later task adds `value = { ... }` when a project needs it.
- A display rule on a core field. Core fields keep their legend and bands.
- A display rule on a dotted path. The root field's column carries it.
- The table cell. `show-a-declared-fields-display-in-the-table` applies the rule in the render layer.

== Dogfood

One generic key covers every declared type, where a numeric-only `scale` does not. The budget pack uses it to label `x-difficulty` with the old anchors. The cut keeps the labels the core had.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project labels a declared field without a core field].
+ #Helps(maintainer, to: break-rather-than-hoard)[one key covers every declared type].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
