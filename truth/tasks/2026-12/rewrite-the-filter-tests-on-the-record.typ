#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Rewrite the filter tests on the record",
  x-kind: "refactor",
  x-priority: (
    impact: 4,
    confidence: 0.95,
    ease: 7,
  ),
  x-difficulty: 2,
  tags: ("mt", "stateless"),
  x-assignee: "agent",
  status: proposed(2026, 12, 11),
  links: depends-on(
    "swap-every-filter-to-the-typst-record.typ",
  ),
)
== AS-IS

The filter tests spell their expressions in `evalexpr`, the language the swap replaced.

+ Run `cargo test -p mindtape filter::`. The expressions are `evalexpr` strings.
+ `crates/mindtape/src/filter/tests.rs`, `expr_tests.rs`, `dispatch_tests.rs` and `extras_tests.rs` hold 88 of them.
+ 🔴 A test proving bare names, `none` and a truth value would have no expression to prove it against.

== TO-BE

- 🟢 Every expression in these four files is Typst: bare fields, `not`, `and`, `or`, `== none`, and a real boolean where a flag reads.
- 🟢 Every case keeps its assertion against a Typst diagnostic. That covers a missing field, a dotted path, a kebab name, an `x-` field, a declared extra, a type mismatch and a syntax error.
- 🟢 Every test that asserts an error message asserts the line and column in the author's string.

```rust
let filter = Filter::parse("priority > 5 and status == \"wip\"")?;
assert!(filter.matches(&task, &config)?);
```

== Changes

- `crates/mindtape/src/filter/tests.rs`: 25 expressions, the match-all filter and the select loop.
- `crates/mindtape/src/filter/expr_tests.rs` and `dispatch_tests.rs`: 40 expressions over the tree helpers and the word dispatch.
- `crates/mindtape/src/filter/extras_tests.rs`: 23 expressions over `x-` slots, declared extras and derived names.

== Out of scope

- The string, predicate and view tests: the next two waves.
- Any behavior change. Report a test that would need one instead of rewriting it.

== Dogfood

The suite is what lets the swap land at all. A red test here is the only proof a project's old query still means what it did.

== Goals

+ #Helps(maintainer, to: keep-changes-safe)[because the suite proves the engine swap kept every documented answer].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, match-docs-to-code, break-rather-than-hoard).
