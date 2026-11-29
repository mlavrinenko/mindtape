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

The docs call a one-element array a list, and the same page already spells a list the JSON Schema way.

+ Read `www/content/config.typ`.
+ 🔴 It writes `returns = ["path"]` and says "Wrap one in a one-element array for a list".
+ 🔴 `parse.rs` refuses `["path"]`: `path` is a shorthand, and a shorthand cannot sit in a `type` array. The page shows a spelling the binary rejects.
+ Line 490 already spells a list as `{ type = "array", items = "string" }`. The page disagrees with itself.

```
$ grep -n 'returns = \[' www/content/*.typ
www/content/config.typ:331:returns = ["path"]
www/content/rules.typ:176:returns = ["path"]
```

== Environment

- `mt` built from `main` at `c01cf7d6`, on Linux.
- `www/content/config.typ`, `www/content/rules.typ` and `www/content/filters.typ`.

== TO-BE

- 🟢 Every page spells a list as `{ type = "array", items = "path" }`.
- 🟢 `just docs check` and the `outdatty` group pass.

```
$ grep -n 'returns = \[' www/content/*.typ
www/content/config.typ:331:returns = { type = "array", items = "path" }
```

== Changes

- `www/content/config.typ:331,348,385,389,390,391`: the list spelling.
- `www/content/rules.typ:176` and `www/content/filters.typ:160`: the same.
- `.config/outdatty.lock`: re-record the pages that change.
- `CHANGELOG.md`: one `[Unreleased] / Changed` entry.

== Out of scope

- `www/content/templates.typ:196`. `kind: "int"` is a slot kind, not a field type.
- `www/content/dsl.typ`. Its `= Fields` section at `dsl.typ:32` documents task-file fields, not a field's `type`.
- The `values` to `enum` text at `www/content/config.typ:481`. `read-a-fields-allowed-values-from-enum` owns it.
- The `example` to `examples` text at `www/content/config.typ:485`. `rename-a-fields-example-to-examples` owns it.

== Dogfood

This repo's docs site is the adopter's only reference, and `just docs check` reads every page.

== Goals

+ #Helps(maintainer, to: match-docs-to-code)[every page spells the type language the binary reads].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe).
