#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Write a path list in the skill's filter reference",
  kind: "dev",
  priority: ice(
    impact: 3,
    confidence: 0.9,
    ease: 8,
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
+ 🔴 #raw("skills/mindtape/references/filters.md"): the `count_paths` bullet spells a path field as `["path"]`

```
$ grep -n '\["path"\]' skills/mindtape/references/filters.md
skills/mindtape/references/filters.md:127:  `["path"]` derived field holds inside the path sets.
```

== TO-BE

- 🟢 The reference spells a path list as `{ type = "array", items = "path" }`.

```
$ grep -n '\["path"\]' skills/mindtape/references/filters.md || echo none
none
```

== Changes

- `skills/mindtape/references/filters.md`: the `["path"]` mention in the `count_paths` bullet.
- `.config/outdatty.lock`: re-record the page.

== Out of scope

- `www/content/filters.typ`. `teach-the-json-schema-type-language-in-the-docs` owns it.

== Dogfood

An agent reads the skill with no site access. The reference is its only spelling of a path list.

== Goals

+ #Helps(maintainer, to: match-docs-to-code)[the skill spells the type language the binary reads].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe).
