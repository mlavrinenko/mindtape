#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Score a formula in Typst",
  x-kind: "refactor",
  x-priority: (
    impact: 3,
    confidence: 0.95,
    ease: 7,
  ),
  x-difficulty: 2,
  tags: ("mt", "stateless"),
  x-assignee: "agent",
  status: done(2026, 12, 14),
  links: depends-on(
    "swap-every-filter-to-the-typst-record.typ",
  ),
)
== AS-IS

A formula collector is the one place `evalexpr` actually evaluates, with the record's leaves bound as variables.

+ Run `mt ls`. `query = { formula = "round(impact * confidence * ease * 0.09)", field = "x-priority" }` runs `eval_with_context`.
+ `crates/mindtape/src/collect/formula.rs` binds every leaf and checks the result against `returns`.
+ 🔴 The formula language has its own `round`, `if` and arithmetic, and a record it cannot index.

== TO-BE

- 🟢 A formula is Typst over the record's leaves as bare names, returning a number, a boolean or text.
- 🟢 `if` and arithmetic are Typst's own. `round` is the one name the formula prelude binds, to `calc.round`, so no config's formula changes.
- 🟢 The four `Problem` cases keep their field reference. They cover a record the task lacks, a field that is not a record, a leaf the record does not carry, and a leaf that is not a number.
- 🟢 25 formula tests are rewritten.

```toml
[[tasks.collectors]]
name = "priority"
query = { formula = 'round(impact * confidence * ease * 0.09)', field = "x-priority" }
returns = "number"
```

== Changes

- `crates/mindtape/src/collect/formula.rs`: `CompiledFormula::new` compiles one query over a prelude holding the `round` alias, and `evaluate` calls it with the record's leaves.
- `crates/mindtape/src/collect/formula_scan.rs`: the static leaf scan, which also skips set/show rule targets, refuses a leaf named `round` and an assignment.
- `crates/mindtape/src/config/collect_formula.rs`: the load check compiles instead of parsing.
- `crates/mindtape/src/config/params.rs`: a parameter rewrite spaces a hyphen as Typst subtraction.
- `crates/mindtape/src/collect/formula_tests.rs` and `formula_scan_tests.rs`: 25 expressions rewritten, with cases for the leaf scan, set/show rules, assignment refusal and module reads.
- `crates/mindtape/src/packs/`, `www/content/priority.typ` and `www/content/rules/collectors.typ`: the pack formulas and the formula docs use Typst.
- As built, a field access on a Typst module reads the standard library rather than the record. Config load refuses a formula that reads a leaf named `round`, with a hint to rename it.


== Out of scope

- A formula that reads another task: the collector evaluates one record.
- The `returns` check and the integral result rule.

== Dogfood

This repo's `x-priority` is the fixture: its ICE formula reads the same three leaves under a different name.

== Goals

+ #Helps(adopter, to: keep-the-engine-agnostic)[because a formula uses the arithmetic Typst already has instead of a second evaluator].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
