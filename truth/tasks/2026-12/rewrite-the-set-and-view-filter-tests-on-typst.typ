#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Rewrite the set and view filter tests on Typst",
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
    "rewrite-the-string-filter-tests-on-typst.typ",
  ),
)
== AS-IS

The set, view, derived and date tests spell their expressions in the old language.

+ Run `cargo test -p mindtape filter::views`. `in_view`, `@name`, `count(...)` and `len(...)` are old strings.
+ `aggregate_tests.rs`, `views_tests.rs`, `in_view_tests.rs`, `derived_tests.rs`, `dict_field_tests.rs` and the five small date files hold 74 more.
+ 🔴 A set-wide question written as an array method has no test.

== TO-BE

- 🟢 Every expression is Typst: `tasks.filter(t => …).len()`, `links.any(l => …)`, `in_view("name")` and the `@name` sugar keep their spelling.
- 🟢 A date compares as a `datetime`: `modified > datetime.today() - duration(days: 30)` has one test, beside the `ago("1 day")` form it replaces.
- 🟢 The 1,269-task listing keeps its budget: one compiled query, one record per task.

== Changes

- `crates/mindtape/src/filter/aggregate_tests.rs`, `views_tests.rs` and `in_view_tests.rs`: 22 expressions over the set and the views.
- `crates/mindtape/src/filter/derived_tests.rs` and `dict_field_tests.rs`: 20 expressions over derived names and dictionary properties.
- `crates/mindtape/src/filter/date_tests.rs`, `datetime_tests.rs`, `modified_tests.rs`, `links_tests.rs` and `paths_tests.rs`: 32 expressions over dates, edges and file paths.

== Out of scope

- The other surfaces' tests: their own tasks.
- Retiring `in_view` and the `@name` sugar. They stay project vocabulary.

== Dogfood

The views in this repo's config are the fixtures. `mt ls @agent` and `mt ls @blocked` must answer the same rows.

== Goals

+ #Helps(maintainer, to: keep-changes-safe)[because a set-wide question and a clock rule keep the answers the old spellings gave].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, match-docs-to-code, break-rather-than-hoard).
