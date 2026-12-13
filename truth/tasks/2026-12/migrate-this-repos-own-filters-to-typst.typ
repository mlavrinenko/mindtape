#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Migrate this repo's own filters to Typst",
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
    "rewrite-the-set-and-view-filter-tests-on-typst.typ",
  ),
)
== AS-IS

This repo's own config and its examples still spell every filter the old way.

+ Run `mt ls @agent`. The view's `filter`, the rule's `when` and the collector's `when` are `evalexpr` strings.
+ `examples/rules/.mindtape/config.toml`, `examples/api-service/.mindtape/config.toml` and 19 more carry the same spelling.
+ 🔴 `just check-examples` asserts one literal old string in a shell script. The examples gate pins the language too.

== TO-BE

- 🟢 Every filter-dialect expression in `.mindtape/config.toml` and the 21 configs under `examples/` is Typst.
- 🟢 The helper words still answer at this commit. The next task deletes them, so this one reviews as a spelling change.
- 🟢 `www/generate-*.sh` and `contrib/jq/` fixtures that type an expression change in the same pass. A re-record does not reintroduce the old spelling.
- 🟢 `just check-examples` passes with a Typst assertion, and `mt check` stays at one pass.

```toml
[views.agent]
filter = 'x-assignee == "agent" and not terminal'
```

== Changes

- `.mindtape/config.toml`: the four `[[tasks.rules]]`, the body rules and the eight view filters.
- `examples/`: the same keys in 21 configs, plus each collector's `when`, each a `docs:slice` the docs render.
- `.just/scripts/check-examples.sh` and `contrib/jq/fixtures/`: the literal string the gate asserts and the resolved-config fixture.

== Out of scope

- Conditions, display rules, commit rules and formulas: each migrates with the task that swaps its engine.
- Terminal tasks in `truth/tasks/` keep the spelling their author wrote.

== Dogfood

This is the dogfood: the repo's own policy runs on the engine its projects will run on.

== Goals

+ #Helps(adopter, to: keep-the-engine-agnostic)[because this repo stops being a special case and runs the same Typst a project writes].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
