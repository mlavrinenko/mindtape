#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Retire the helper words for their Typst spelling",
  x-kind: "refactor",
  x-priority: (
    impact: 5,
    confidence: 0.9,
    ease: 5,
  ),
  x-difficulty: 3,
  tags: ("mt", "stateless"),
  x-assignee: "agent",
  status: proposed(2026, 12, 11),
  links: depends-on(
    "migrate-this-repos-own-filters-to-typst.typ",
  ),
)
== AS-IS

The helper words survive the swap as a Typst prelude this crate generates for every project.

+ Run `mt ls 'has(estimate) && has_tag("found")'`. Both words come from the generated prelude.
+ Run `mt ls 'contains("bug", title)'`. The case rule and the default fields live in our Typst, not the project's.
+ 🔴 A project cannot redefine a word without shadowing it in every query.

== TO-BE

- 🟢 Each word becomes the Typst it stood for: `has(x)` to `x != none`, `miss(x)` to `x == none`, `has(d, k)` to `k in d`, `has_tag(t)` to `t in tags`, `has_link(k)` to `links.any(l => l.kind == k)`.
- 🟢 `matches(f, "re")` becomes `f.contains(regex("re"))`, `word(f, 1)` a `split` and `first`, `len(x)` an `.len()`, `count(e)` a `tasks.filter(…).len()`.
- 🟢 `changed`, `touches` and `stale` keep a spelled function because no data reaches them. They are the only names left, and the docs say why.
- 🟢 The prelude in `filter/prelude.rs` shrinks to the bindings it cannot delete, and a config that still spells a retired word fails to compile.

== Changes

- `crates/mindtape/src/filter/prelude.rs`: delete the retired words, keep the bindings and the three git and clock readers.
- `crates/mindtape/src/filter/mod.rs`: the parse path stops emitting the wrapper lines the words needed.
- `crates/mindtape/src/filter/*_tests.rs`: a test that still spells a retired word goes with it.
- `crates/mindtape-cli/src/cmd/find.rs`: the search terms desugar to the Typst the page teaches, not to `contains()`.
- `truth/tasks/` and `www/content/`: the spelling of every quoted query follows, in the docs task.


== Out of scope

- The exact spelling for a case-insensitive search, and for a bare `terminal`. The owner approves both before the first test changes.
- `in_view` and `@name`: they read the config, which no Typst expression can.

== Dogfood

This repo's config is the first file we rewrite. `mt check` on the backlog proves no query keeps the old spelling.

== Goals

+ #Helps(adopter, to: keep-the-engine-agnostic)[because the words a project writes become Typst's own, not a vocabulary this crate must keep].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
