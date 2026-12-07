#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Ship a pack per framework",
  x-kind: "refactor",
  priority: ice(
    impact: 3,
    confidence: 0.9,
    ease: 6,
  ),
  x-priority: (impact: 3, confidence: 0.9, ease: 6),
  x-difficulty: 3,
  tags: ("mt", "stateful"),
  x-assignee: "agent",
  status: proposed(2026, 12, 6),
  links: depends-on("ship-the-ice-pack.typ"),
)

== AS-IS

The core carries five frameworks in `frameworks.toml`, and only ICE has a pack.

+ 🔴 `crates/mindtape/src/framework/frameworks.toml` holds RICE, WSJF, Eisenhower and MoSCoW.
+ 🔴 A project that needs RICE writes `[tasks.priority] framework = "rice"` by hand.
+ 🔴 `crates/mindtape/src/packs/` holds one framework pack.

```
$ ls crates/mindtape/src/packs/
budget.toml  commits.toml  dogfood.toml  flow.toml  ice.toml  tasks.toml  tweaks.toml  wip-caps.toml
```

== TO-BE

- 🟢 Four packs: `mindtape:rice`, `mindtape:wsjf`, `mindtape:eisenhower`, `mindtape:moscow`.
- 🟢 Each declares its record field, its collector and the `required` rule that holds every open task to it.
- 🟢 Each record field carries an `examples` entry, so `mt check` fills the built-in template slot.
- 🟢 Each is one line: `extends = ["mindtape:rice"]`.
- 🟢 A project that needs its own engine writes a collector and a `score.typ`, with no pack.
- 🟢 The packs keep `[tasks.priority]` until `cut-priority-from-the-core`.

```toml
# mindtape:rice
[tasks.fields.x-priority]
type = { type = "object", properties = {
  reach = { type = "integer", minimum = 0, maximum = 10 },
  impact = { type = "integer", minimum = 1, maximum = 5 },
  confidence = { type = "number", minimum = 0, maximum = 1 },
  effort = { type = "integer", minimum = 1, maximum = 10 },
} }
required = "!terminal"
examples = [{ reach = 5, impact = 3, confidence = 0.8, effort = 5 }]

[[tasks.collectors]]
name = "priority"
when = "!terminal"
query = { formula = "round(reach * impact * confidence / effort * 0.18)", field = "x-priority" }
returns = { type = "integer", minimum = 0, maximum = 9 }
display = [
  { when = "value <= 2", value = "🟢 low", color = "green" },
  { when = "value <= 6", value = "🟡 normal", color = "yellow" },
  { when = "value <= 9", value = "🔴 high", color = "red" },
]
```

```toml
# mindtape:eisenhower, a categorical framework as a nested `if`
query = { formula = "if(urgent && important, 9, if(important, 6, if(urgent, 3, 0)))", field = "x-priority" }
```

```toml
# mindtape:moscow, a categorical framework over a string
query = { formula = "if(level == \"must\", 9, if(level == \"should\", 6, if(level == \"could\", 3, 0)))", field = "x-priority" }
```

```toml
# a project's own engine, no pack
[[tasks.collectors]]
name = "priority"
when = "!terminal"
query = { typst = "score.typ", function = "score", field = "x-priority" }
returns = { type = "integer", minimum = 0, maximum = 9 }
```

== Changes

- `crates/mindtape/src/packs/rice.toml`: the record field, the collector and the rule.
- `crates/mindtape/src/packs/wsjf.toml`: the same shape.
- `crates/mindtape/src/packs/eisenhower.toml`: the same shape, a categorical formula.
- `crates/mindtape/src/packs/moscow.toml`: the same shape, a categorical formula.
- `crates/mindtape/src/config/pack_registry.rs`: register the four packs.

== Rollback

Revert the commit. The packs return to `[tasks.priority] framework = "<name>"`, and a task that wrote `x-priority` keeps the value as an extra the core ignores.

== Out of scope

- The ICE pack. `ship-the-ice-pack` carries it.
- The core cut. `cut-priority-from-the-core` removes `[tasks.priority]`, `framework/` and `numeric.rs`.
- The docs. `cut-the-priority-docs` carries the page.

== Dogfood

The four packs are the same shape as `mindtape:ice`. A project picks one line and gets the field, the score and the rule.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[each framework is one line].
+ #Helps(maintainer, to: break-rather-than-hoard)[the framework registry dies with the field].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
