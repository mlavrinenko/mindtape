#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Let a collector carry a display",
  x-kind: "feat",
  priority: ice(
    impact: 3,
    confidence: 0.9,
    ease: 5,
  ),
  x-difficulty: 3,
  tags: ("mt", "cli", "stateless"),
  x-assignee: "agent",
  status: proposed(2026, 12, 6),
  links: depends-on("let-a-derived-field-be-a-column.typ"),
)

== AS-IS

A collector's value renders raw, with no label and no color.

+ 🔴 `crates/mindtape/src/config/collect.rs:34` `CollectorSpec` has no `display` key.
+ 🔴 `crates/mindtape-cli/src/render/extra.rs:42` applies `display` only to a declared `x-` field.

```
$ mt ls --columns title,derived.score
TITLE  SCORE
A      6
```

== TO-BE

- 🟢 `display` is a list of rules on a collector, first match wins.
- 🟢 `when` reads `value`. An absent `when` matches every value.
- 🟢 `value` replaces the cell text, and `color` colors it.
- 🟢 The raw value still backs a filter, a sort, `--json` and CSV.
- 🟢 A malformed `when`, a name other than `value`, or a function call is a config error.
- 🟢 A missing value matches no rule.
- 🟢 `mt config show --resolved` prints the rules, and the schema carries them.

```toml
[[tasks.collectors]]
name = "priority"
query = { typst = "score.typ", function = "ice", field = "x-priority" }
returns = { type = "integer", minimum = 0, maximum = 9 }
display = [
  { when = "value <= 2", value = "🟢 low", color = "green" },
  { when = "value <= 6", value = "🟡 normal", color = "yellow" },
  { when = "value <= 9", value = "🔴 high", color = "red" },
]
```

```
$ mt ls --columns title,derived.priority
TITLE  PRIORITY
A      🟡 normal
```

== Changes

- `crates/mindtape/src/config/collect.rs`: `display` on `CollectorSpec`, and its check in `validate_collectors`.
- `crates/mindtape/src/config/display.rs`: a `display_for` for a collector's rules, beside the field's.
- `crates/mindtape-cli/src/render/extra.rs` or a sibling: apply the rule to a derived cell.
- `crates/mindtape/src/config/display_tests.rs`, `crates/mindtape-cli/src/cmd/ls/tests.rs`: the tests.
- `schema/config.schema.json`: regenerate.

== Alternatives

- A `label` key: a fixed label cannot derive from the value, and a glyph is a second spelling of the same text.
- A display rule on the collector's `returns` type: a type is a JSON Schema, and a display is not a keyword.

== Out of scope

- A formula in `value`. A later task adds `value = { ... }` when a project needs it.
- A display rule on a leaf. A collector over the leaf carries it.

== Dogfood

One `display` key covers a declared field and a derived one. The ICE pack labels its score with the same rules the core bands had.

== Goals

+ #Helps(adopter, to: read-tasks-at-a-glance)[a computed value shows its label].
+ #Helps(adopter, to: adopt-in-one-line)[one display key covers a field and a collector].
+ #Neutral(guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
