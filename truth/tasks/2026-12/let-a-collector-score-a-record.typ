#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Let a collector score a record",
  x-kind: "feat",
  priority: ice(
    impact: 3,
    confidence: 0.9,
    ease: 6,
  ),
  x-difficulty: 3,
  tags: ("mt", "stateless"),
  x-assignee: "agent",
  status: proposed(2026, 12, 6),
  links: depends-on("let-a-collector-read-a-record-leaf.typ"),
)

== AS-IS

A pack that carries a score needs a Typst module, and an embedded pack has no directory to resolve one from.

+ 🔴 `crates/mindtape/src/config/collect.rs:75` `CollectorQuery` has three kinds, none of them a formula.
+ 🔴 `crates/mindtape/src/config/pack_registry.rs:145` an embedded pack's `root()` is `None`, so a `typst` query resolves from the project root.
+ 🔴 `crates/mindtape/src/framework/frameworks.toml:18` holds the ICE score as an evalexpr formula the core evaluates.

```
$ mt config show --resolved | grep -A1 'tasks.collectors'
[[tasks.collectors]]
name = "changes"
```

== TO-BE

- 🟢 A collector query takes `formula`, an evalexpr expression over the record's leaves.
- 🟢 `field` names the record the formula reads. Its keys are the formula's variables.
- 🟢 A missing leaf is a collector problem about the key.
- 🟢 A formula that doesn't parse is a config error about the collector.
- 🟢 A formula that fails on a task is a collector problem about the key.
- 🟢 The collector checks the result against `returns`, as a Typst query does.
- 🟢 A pack carries the formula, so `extends = ["mindtape:ice"]` stays one line.

```toml
[[tasks.collectors]]
name = "priority"
when = "!terminal"
query = { formula = "round(impact * confidence * ease * 0.09)", field = "x-priority" }
returns = { type = "integer", minimum = 0, maximum = 9 }
```

```
$ mt ls --json | jq '.tasks[0].derived'
{"priority": 6}
```

== Changes

- `crates/mindtape/src/config/collect.rs`: a `FormulaQuery` variant, its `QUERY_KEYS` entry, and the load-time parse check.
- `crates/mindtape/src/collect/formula.rs`: parse the expression, bind the record's leaves, evaluate, and check `returns`.
- `crates/mindtape/src/collect/mod.rs`: the `CompiledQuery` arm.
- `crates/mindtape/src/collect/tests.rs`: the tests.
- `schema/config.schema.json`: regenerate.

== Alternatives

- A Typst module in the pack: an embedded pack has no directory, so the module would resolve from the project root and the pack would need a second line.
- A project-provided `score.typ`: the pack would document a second line, and `adopt-in-one-line` would break.
- A directory pack with a `score.typ`: the embedded packs are single TOML files, so this changes the pack format.

== Out of scope

- A formula over the whole task. The `field` key names one record.
- A formula in `display.value`. A later task adds it.

== Dogfood

The ICE score is an evalexpr formula today. Moving it into a collector keeps the expression and drops the framework registry.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a pack carries a score without a Typst module].
+ #Helps(adopter, to: keep-the-engine-agnostic)[one expression engine covers a framework and a collector].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
