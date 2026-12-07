#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Cut the priority docs to a record and a formula",
  x-kind: "docs",
  priority: ice(
    impact: 3,
    confidence: 0.9,
    ease: 5,
  ),
  x-priority: (impact: 3, confidence: 0.9, ease: 5),
  x-difficulty: 2,
  tags: ("www", "docs", "stateless"),
  x-assignee: "agent",
  status: proposed(2026, 12, 6),
  links: depends-on("cut-priority-from-the-core.typ"),
)

== AS-IS

The Priority page covers a core field with a scale, bands and a framework registry the cut removes.

+ 🔴 `www/content/priority.typ:33` opens "A task's `priority` holds a number on a scale", and `:42` renders `scale-span(fw.scales.priority)`.
+ 🔴 `www/content/priority.typ:55` teaches `[tasks.priority] framework = "ice"` and the built-in frameworks.
+ 🔴 `www/utils/framework-notes.typ` builds the scale and framework tables from `[tasks.priority]`.
+ 🔴 `www/generate-facts.sh` reads `priority` from `defaults.toml`.
+ 🔴 `www/content/columns.typ:93`, `config.typ:150`, `packs.typ:147`, `comparison.typ:117` and `concepts.typ:188` name the core field.

```
$ grep -rn 'tasks.priority' www/content/priority.typ
47:`[tasks.priority]` sets the scale with `kind` (`int` or `real`), `min` and
```

== TO-BE

- 🟢 The Priority page covers a record field and a formula column: `x-priority` holds the inputs, `derived.priority` holds the score.
- 🟢 The page shows the `mindtape:ice` pack as the one-line adoption.
- 🟢 The scale, band and framework tables disappear with the core table.
- 🟢 Every other page names `x-priority` or `derived.priority`, or drops the mention.
- 🟢 The skill references and the contrib scripts use the new spelling.
- 🟢 `just docs build` and `just check` pass.

```
$ grep -rn 'tasks.priority' www/content/priority.typ
# no output
```

== Source of truth

`www/content/priority.typ` and `www/utils/framework-notes.typ` are the prose. `www/generate-facts.sh`, `crates/mindtape/src/packs/ice.toml` and `examples/priority/` are the data. The page must match the pack the cut leaves.

== Changes

- `www/content/priority.typ`: rewrite around `x-priority` and `derived.priority`, and drop the scale and framework tables.
- `www/utils/framework-notes.typ`: drop the scale and framework builders, or repoint them at the pack.
- `www/generate-facts.sh` and `www/frameworks.jq`: read the pack, not `defaults.toml`.
- `www/generate-api-service.sh`, `generate-guides.sh` and `generate-reference.sh`: write `x-priority` and `derived.priority`.
- `www/utils/dsl-field-notes.typ`, `canonical-field-notes.typ` and `filter-field-notes.typ`: drop the core entry.
- `www/content/columns.typ`, `config.typ`, `packs.typ`, `comparison.typ`, `concepts.typ`: point at the new spelling or drop the mention.
- `skills/mindtape/references/filters.md`, `add-slots.md`, `hand-editing.md`: use the new spelling.
- `contrib/jq/reports/essentials.jq`, `contrib/jq/import/*.jq` and their fixtures: read `extras.x-priority` and `derived.priority`.

== Out of scope

- The core cut. `cut-priority-from-the-core` carries it.
- A new page for the collector. The Priority page carries the example.

== Dogfood

The Priority page is the one place a reader learns how a project scores work. It must show the shape the flagship's own config uses, not the core table the cut removes.

== Goals

+ #Helps(maintainer, to: match-docs-to-code)[the page matches the pack the cut leaves].
+ #Helps(adopter, to: explain-itself)[a reader gets the record and the formula from one page].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, break-rather-than-hoard).
