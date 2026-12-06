#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Let a collector read a record leaf",
  x-kind: "feat",
  priority: ice(
    impact: 3,
    confidence: 0.95,
    ease: 9,
  ),
  x-difficulty: 2,
  tags: ("mt", "stateless"),
  x-assignee: "agent",
  status: proposed(2026, 12, 6),
)

== AS-IS

A collector's `field` reads only the root `x-` slot, so a leaf of a record field never reaches the function.

+ 🔴 `crates/mindtape/src/rules/typst.rs:329` `field_value` does `task.extras.get(name)`, which misses `x-priority.impact`.
+ 🔴 `field = "x-priority.impact"` hands the function `none`, while `field = "x-priority"` hands it the record.

```
$ mt ls --json | jq '.tasks[0].derived'
{"score": 0}
```

== TO-BE

- 🟢 `field = "x-priority.impact"` hands the function the leaf's value.
- 🟢 `field = "x-priority"` still hands it the record.
- 🟢 Any depth works: `x-priority.impact.score`.
- 🟢 A missing leaf is `none`, as a missing root is.
- 🟢 A dotted name under a field the config doesn't declare is a config error about the root.

```
$ mt ls --json | jq '.tasks[0].derived'
{"score": 6}
```

== Changes

- `crates/mindtape/src/rules/typst.rs`: `field_value` reads an `x-` name through `fields::walk`, which already walks a dotted path.
- `crates/mindtape/src/config/collect.rs`: `validate_typst` refuses a `field` whose root the config doesn't declare.
- `crates/mindtape/src/rules/typst_tests.rs`: the red test first, a leaf reaching the function.
- `crates/mindtape/src/collect/typst_tests.rs`: a collector over a leaf.

== Alternatives

- A second `field` key on the collector: the query already carries one, and a second spelling would split the read.
- A `leaf` key: the dotted name is the spelling a filter, a sort and a column already use.

== Out of scope

- A formula query. `let-a-collector-score-a-record` carries it.
- A leaf's own `display`. A collector over the leaf carries it.

== Dogfood

A record field's leaves are already filter, sort and column names. The collector reads the same names, so one spelling covers every reader.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a collector reads a leaf of a record field].
+ #Helps(adopter, to: keep-the-engine-agnostic)[one dotted name covers a filter, a sort, a column and a collector].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
