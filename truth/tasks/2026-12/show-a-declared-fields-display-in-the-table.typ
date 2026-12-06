#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Show a declared field's display in the table",
  x-kind: "feat",
  priority: ice(
    impact: 3,
    confidence: 0.9,
    ease: 5,
  ),
  x-difficulty: 2,
  tags: ("mt", "stateless"),
  x-assignee: "agent",
  status: done(2026, 12, 6),
  links: depends-on("let-a-declared-field-carry-a-display.typ"),
)

== AS-IS

A declared field's cell ignores the display rules the config declares.

+ 🔴 `crates/mindtape-cli/src/render/extra.rs:29` `cell` returns the raw value with `glyph: None, color: None`.
+ 🔴 `crates/mindtape-cli/src/render/columns.rs:205` `facts` derives `nonempty()` and `contested()` from `cell().text`.
+ 🔴 A dotted column such as `x-assignee.roles` would take the root field's rules.

```
$ mt ls --columns title,x-difficulty
TITLE                    X-DIFFICULTY
Cut the login redirect   2
```

== TO-BE

- 🟢 `extra::cell` resolves the field's first matching rule and parses its color.
- 🟢 An unknown color renders uncolored, the same as a legend's color.
- 🟢 `extra::raw` keeps the raw value, so CSV and `--json` do not change.
- 🟢 `columns::facts` derives `nonempty()` and `contested()` from `extra::raw`. A label never makes a blank value look present.
- 🟢 A dotted path renders by its type. The root field's rules apply to the root column only.
- 🟢 `mt ls --columns x-difficulty` shows the label and the color.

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

```
$ mt ls --columns title,x-difficulty
TITLE                    X-DIFFICULTY
Cut the login redirect   🟢 junior
```

== Changes

- `crates/mindtape-cli/src/render/extra.rs`: resolve the rule, parse the color, and keep `raw` for CSV.
- `crates/mindtape-cli/src/render/columns.rs`: derive `nonempty()` and `contested()` from `extra::raw`.

== Alternatives

- Derive the facts from the display text. A label would make a column look non-empty when the value is missing.
- Apply the root's rules to a dotted path. A leaf's label is not the root's.

== Out of scope

- The library key. `let-a-declared-field-carry-a-display` carries it.
- The core cut. `cut-difficulty-from-the-core` carries it.

== Dogfood

The budget pack's `x-difficulty` labels show in `mt ls`. The cut keeps the labels the core had.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a declared field's label reaches the table].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
