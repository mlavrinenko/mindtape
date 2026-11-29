#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Teach the JSON Schema type language in the docs",
  kind: "fix",
  priority: ice(
    impact: 3,
    confidence: 0.9,
    ease: 6,
  ),
  difficulty: 2,
  tags: ("docs", "www", "stateless"),
  assignee: "agent",
  status: proposed(2026, 11, 30),
)

== AS-IS

The docs still show the retired list spelling.

+ Read `www/content/config.typ`.
+ 🔴 It writes `returns = ["path"]` and calls `["string"]` a list, and the config spells a list as `{ type = "array", items = "path" }`.
+ The same spelling appears in `www/content/rules.typ:176`.

```
$ grep -n 'returns = \[' www/content/*.typ
www/content/config.typ:331:returns = ["path"]
www/content/rules.typ:176:returns = ["path"]
```

== Environment

- `mt` built from `main` at `5b49d4aa`, on Linux.
- `www/content/config.typ`, `www/content/rules.typ` and `www/content/filters.typ`.

== TO-BE

- 🟢 Every page spells a list as `{ type = "array", items = "path" }`.
- 🟢 A page that describes a field's `type` names JSON Schema and states the subset.
- 🟢 `just docs check` and the `outdatty` group pass.

```
$ grep -n 'returns = \[' www/content/*.typ
www/content/config.typ:331:returns = { type = "array", items = "path" }
```

== Changes

- `www/content/config.typ:331,348,385,389,390,391`: the list spelling.
- `www/content/rules.typ:176` and `www/content/filters.typ:160`: the same.
- `www/content/dsl.typ`: the field `type` section names JSON Schema and the subset.
- `.config/outdatty.lock`: re-record the pages that change.
- `CHANGELOG.md`: one `[Unreleased] / Changed` entry.

== Out of scope

- `www/content/templates.typ:196`. `kind: "int"` is a slot kind, not a field type.
- The `values` to `enum` rename. The task that lands it owns the page text it changes.

== Dogfood

This repo's docs site is the adopter's only reference, and `just docs check` reads every page.

== Goals

+ #Helps(maintainer, to: match-docs-to-code)[every page spells the type language the binary reads].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe).
