#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Ship the ICE pack",
  x-kind: "refactor",
  priority: ice(
    impact: 4,
    confidence: 0.85,
    ease: 4,
  ),
  x-priority: (impact: 4, confidence: 0.85, ease: 4),
  x-difficulty: 4,
  tags: ("mt", "stateful"),
  x-assignee: "agent",
  status: done(2026, 12, 7),
  links: depends-on(
    "let-a-collector-read-a-record-leaf.typ",
    "let-a-derived-field-be-a-column.typ",
    "let-a-collector-carry-a-display.typ",
    "let-a-collector-score-a-record.typ",
    "let-a-field-example-hold-a-record.typ",
  ),
)

== AS-IS

The core carries the ICE framework in `frameworks.toml`, and the pack sets only `framework = "ice"`.

+ 🔴 `crates/mindtape/src/framework/frameworks.toml:18` holds the ICE score as an evalexpr formula the core evaluates.
+ 🔴 `crates/mindtape/src/packs/ice.toml:17` sets `framework = "ice"`, so the pack carries no field, no collector and no display.

```
$ mt config show --resolved | grep -A4 'tasks.priority'
[tasks.priority]
allow-manual = false
anchors = []
example = 3.0
framework = "ice"
```

== TO-BE

- 🟢 `mindtape:ice` declares `x-priority`, a record of `impact`, `confidence` and `ease`.
- 🟢 The pack declares the `priority` collector, a formula over the record's leaves.
- 🟢 The pack declares the `display` rules the core bands had.
- 🟢 The pack declares `required = "!terminal"`, so every open task carries the record.
- 🟢 The record field carries an `examples` entry, so `mt check` fills the built-in template slot.
- 🟢 The dogfood config extends `mindtape:ice` and writes `x-priority` beside `priority` until the cut.
- 🟢 The pack keeps `[tasks.priority]` until `cut-priority-from-the-core`.

```toml
# mindtape:ice
[tasks.fields.x-priority]
type = { type = "object", properties = {
  impact = { type = "integer", minimum = 1, maximum = 10 },
  confidence = { type = "number", minimum = 0, maximum = 1 },
  ease = { type = "integer", minimum = 1, maximum = 10 },
} }
required = "!terminal"
examples = [{ impact = 3, confidence = 0.9, ease = 6 }]

[[tasks.collectors]]
name = "priority"
when = "!terminal"
query = { formula = "round(impact * confidence * ease * 0.09)", field = "x-priority" }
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

- `crates/mindtape/src/packs/ice.toml`: the record field, the collector, the display and the rule.
- `crates/mindtape/src/config/pack_registry.rs`: register the pack.
- `.mindtape/config.toml`: the dogfood extends `mindtape:ice`.
- `.mindtape/templates/*.typ`: write `x-priority` beside `priority` in the templates and the open tasks until the cut.

== Rollback

Revert the commit. The pack returns to `[tasks.priority] framework = "ice"`, and a task that wrote `x-priority` keeps the value as an extra the core ignores.

== Out of scope

- The other four packs. `ship-a-pack-per-framework` carries them.
- The core cut. `cut-priority-from-the-core` removes `[tasks.priority]`, `framework/` and `numeric.rs`.
- The docs. `cut-the-priority-docs` carries the page.

== Dogfood

The flagship extends `mindtape:ice`. The pack is the one line a project copies, and the record, the score and the rule arrive together.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[the flagship's framework is one line].
+ #Helps(maintainer, to: break-rather-than-hoard)[the ICE definition leaves the core].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
