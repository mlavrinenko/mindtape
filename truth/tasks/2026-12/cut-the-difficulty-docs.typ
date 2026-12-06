#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Cut the difficulty rubric from the docs",
  x-kind: "docs",
  priority: ice(
    impact: 3,
    confidence: 0.9,
    ease: 5,
  ),
  x-difficulty: 2,
  tags: ("www", "docs", "stateless"),
  x-assignee: "agent",
  status: done(2026, 12, 6),
  links: depends-on("let-a-declared-field-carry-a-display.typ"),
)

== AS-IS

The Priority page shows a core field the project is about to drop.

+ 🔴 `www/content/priority.typ:55` opens `= Difficulty` and renders `anchors-table`.
+ 🔴 `www/utils/framework-notes.typ:122` builds the anchors table from `[tasks.difficulty.anchors]`.
+ 🔴 `www/generate-facts.sh:126` reads `difficulty` from `defaults.toml`.
+ 🔴 `www/content/config.typ:151`, `rules.typ:72`, `split-oversized-tasks.typ:51`, `templates.typ:152`, `comparison.typ:217` and `concepts.typ:188` name the core field.
+ 🔴 `skills/mindtape/references/filters.md:23`, `add-slots.md:44`, `hand-editing.md:20` and `contrib/ask-refactoring/*.sh` name it.

```
$ grep -rn 'difficulty' www/content/priority.typ
55:= Difficulty
57:`difficulty` is a second number ...
```

== TO-BE

- 🟢 The Priority page covers priority only. The `= Difficulty` block, the `anchors-table` import and the `scale-span(fw.scales.difficulty)` call disappear.
- 🟢 `www/utils/framework-notes.typ` drops `anchors-table`.
- 🟢 `www/generate-facts.sh` reads `priority` only.
- 🟢 Every other page names `x-difficulty` as a declared field, or drops the mention.
- 🟢 The skill references and the contrib scripts use `x-difficulty`.
- 🟢 `just docs` and `just check` pass.

```
$ grep -rn 'difficulty' www/content/priority.typ
# no output
```

== Source of truth

`www/content/priority.typ` and `www/utils/framework-notes.typ` are the prose. `www/generate-facts.sh` and `crates/mindtape/src/config/defaults.toml` are the data. The page must match the config the cut leaves.

== Changes

- `www/content/priority.typ`: drop the block, the import and the scale call.
- `www/utils/framework-notes.typ`: drop `anchors-table`.
- `www/generate-facts.sh` and `www/frameworks.jq`: read `priority` only.
- `www/generate-api-service.sh`, `generate-guides.sh` and `generate-reference.sh`: write `x-difficulty`.
- `www/utils/dsl-field-notes.typ`, `canonical-field-notes.typ` and `filter-field-notes.typ`: drop the core entry.
- `www/content/config.typ`, `rules.typ`, `split-oversized-tasks.typ`, `templates.typ`, `comparison.typ`, `concepts.typ`: point at `x-difficulty` or drop the mention.
- `skills/mindtape/references/filters.md`, `add-slots.md`, `hand-editing.md`: use `x-difficulty`.
- `contrib/ask-refactoring/*.sh`: use `x-difficulty`.
- `contrib/jq/reports/essentials.jq` and `contrib/jq/import/*.jq`: drop the `difficulty` key, and regenerate the fixtures.
- `CHANGELOG.md`: record the cut.

== Out of scope

- The core cut. `cut-difficulty-from-the-core` removes the field.
- The pack. `move-the-difficulty-rubric-into-the-budget-pack` carries the rubric.

== Dogfood

The page stops showing a core field the project doesn't have. The rubric lives in the budget pack, and the page points there.

== Goals

+ #Helps(maintainer, to: match-docs-to-code)[the page doesn't mention the field the core dropped].
+ #Helps(adopter, to: adopt-in-one-line)[the page points at the pack that carries the rubric].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, break-rather-than-hoard).
