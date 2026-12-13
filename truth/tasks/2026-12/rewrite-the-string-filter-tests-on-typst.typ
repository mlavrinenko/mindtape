#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Rewrite the string filter tests on Typst",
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
    "rewrite-the-filter-tests-on-the-record.typ",
  ),
)
== AS-IS

The string, predicate and prefix tests spell their expressions in the old language.

+ Run `cargo test -p mindtape filter::strings`. 32 expressions pin `contains`, `word`, `matches` and `in_dict`.
+ `strings_old_tests.rs`, `contains_tests.rs`, `predicates_tests.rs` and `prefix_tests.rs` hold 55 more.
+ 🔴 Each of them misses what a project writes after the helper words retire.

== TO-BE

- 🟢 Every expression is Typst: `text in text`, `title.contains("bug")`, `title.split(" ").first()`, `field.contains(regex("…"))`, `word in verbs`.
- 🟢 Case-insensitivity, punctuation trimming and the first-word rule keep one test each, spelled the way the docs will spell them.
- 🟢 A wrong type on either side of `in` asserts the diagnostic, not a silent false.

== Changes

- `crates/mindtape/src/filter/strings_tests.rs` and `strings_old_tests.rs`: 45 expressions over `contains`, `matches`, `word` and `in_dict`.
- `crates/mindtape/src/filter/predicates_tests.rs` and `prefix_tests.rs`: 25 expressions over `stale`, `has`, `miss` and `starts_with`.

== Out of scope

- The set, view and aggregate tests: the next wave.
- Any change to what a string function answers.

== Dogfood

`mt find` desugars to these words. This wave fixes the spelling the CLI itself generates.

== Goals

+ #Helps(maintainer, to: keep-changes-safe)[because the tests that rewrite them pin the string rules a project writes].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, match-docs-to-code, break-rather-than-hoard).
