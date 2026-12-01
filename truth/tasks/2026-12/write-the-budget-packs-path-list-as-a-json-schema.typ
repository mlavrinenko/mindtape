#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Write the budget pack's path list as a JSON Schema",
  kind: "dev",
  priority: ice(
    impact: 2,
    confidence: 0.9,
    ease: 9,
  ),
  difficulty: 1,
  links: (
    (
      task: "../2026-11/teach-the-json-schema-type-language-in-the-docs.typ",
      kind: "surfaced-by",
      note: none,
    ),
  ),
  tags: ("found", "docs", "stateless"),
  assignee: "agent",
  status: proposed(2026, 12, 1),
)

== AS-IS

A finding records one fact about one path, with the evidence that shows it.

+ Fixing the type language on the config, rules and filters pages
+ 🔴 #raw("crates/mindtape/src/packs/budget.toml"): the header comment spells a path list as `["path"]`, which `parse.rs` refuses

```
$ grep -n '\["path"\]' crates/mindtape/src/packs/budget.toml
crates/mindtape/src/packs/budget.toml:5:# bullet, so `derived.changes` is a `["path"]` list. A glob counts once; the
```

== TO-BE

- 🟢 The comment spells a path list as `{ type = "array", items = "path" }`.

```
$ grep -n '\["path"\]' crates/mindtape/src/packs/budget.toml || echo none
none
```

== Changes

- `crates/mindtape/src/packs/budget.toml`: the `["path"]` mention in the header comment.
- `.config/outdatty.lock`: re-record the `api-service-recipes` group.

== Out of scope

- `www/content/config.typ`, `www/content/rules.typ` and `www/content/filters.typ`. `teach-the-json-schema-type-language-in-the-docs` owns them.

== Dogfood

`mt` embeds the pack in the binary, and its comment is the only spelling of a path list a pack author reads.

== Goals

+ #Helps(maintainer, to: match-docs-to-code)[the pack spells the type language the binary reads].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe).
