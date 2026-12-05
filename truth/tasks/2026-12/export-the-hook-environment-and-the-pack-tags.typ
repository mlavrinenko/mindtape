#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Export the hook environment and the tag names the packs read",
  x-kind: "docs",
  priority: ice(
    impact: 3,
    confidence: 0.9,
    ease: 6,
  ),
  difficulty: 2,
  tags: ("www", "docs", "cli", "stateless"),
  x-assignee: "agent",
  status: proposed(2026, 12, 5),
)

== AS-IS

Three docs tables restate a Rust constant or a pack literal, and no gate reads either side.

+ Add a sixth `MINDTAPE_*` variable to a hook and run `just docs::check`.
+ 🔴 It passes. `www/content/hooks.typ` still lists the five it listed before.
+ 🔴 The five names live in three files as six `const`s:
  `cmd/flip/hooks_cmd.rs:22-29` holds four, `cmd/flip/chain.rs:20` holds
  `MINDTAPE_FLIP_CHAIN`, and `cmd/rm/hooks.rs:58-61` repeats the first two. No
  one place states the set.
+ 🔴 `www/content/require-a-task-shape.typ` spells out `stateful`, `stateless`,
  `no-repro` and `no-ui-ux`. Each is a `has_tag("...")` literal in
  `crates/mindtape/src/packs/tasks.toml`, at `:124`, `:152`, `:308` and `:329`.
+ 🔴 `www/content/concepts.typ` spells out `.mindtape` and `.git`, which
  `crates/mindtape/src/task_source.rs:417` compares against.

== TO-BE

- 🟢 `crates/mindtape-cli/src/cmd/hook_env.rs` holds one `HOOK_ENV` table: each
  variable's name and what it carries. The three call sites read it. A name
  exists once.
- 🟢 `mt _cli --json` carries `hook_env`, and `/hooks/` renders the table from
  it.
- 🟢 `mt _cli --json` carries `pack_tags`: every tag a built-in pack's `when`
  or `assert` reads through `has_tag`, with the pack that reads it.
- 🟢 `www/utils/pack-tag-notes.typ` holds one note per tag, the meaning the
  pack's expression can't state. `/require-a-task-shape/` renders the names
  from the fact and the meanings from the notes, and asserts the two name the
  same set.
- 🟢 `mt _cli --json` carries `reserved_components`, and `/concepts/` renders
  the row from it.
- 🟢 `docs::facts` fails when a name in any of the three has no row on its page.

```
$ jq -r '.pack_tags[] | "\(.tag) \(.pack)"' www/generated/pack-tags.json
stateful mindtape:tasks
stateless mindtape:tasks
no-repro mindtape:tasks
no-ui-ux mindtape:tasks
```

== Source of truth

- `crates/mindtape-cli/src/cmd/flip/hooks_cmd.rs`, `cmd/flip/chain.rs` and
  `cmd/rm/hooks.rs`: the six `const`s the table replaces.
- `crates/mindtape/src/packs/*.toml`: the `when` and `assert` expressions the
  tag extractor walks.
- `crates/mindtape/src/task_source.rs:417`: the reserved-component comparison.
- `www/generated/hook-env.json`, `pack-tags.json` and
  `reserved-components.json`: the three slices the pages read.

== Changes

- `crates/mindtape-cli/src/cmd/hook_env.rs`: `HOOK_ENV`, one row per variable,
  and the three call sites read it instead of their own `const`.
- `crates/mindtape/src/config/packs.rs`: `pack_tags()`, walking each embedded
  pack's `when` and `assert` through the filter parser and collecting every
  `has_tag` literal with its pack.
- `crates/mindtape/src/task_source.rs`: `RESERVED_COMPONENTS`, the two names
  `:417` compares against.
- `crates/mindtape-cli/src/cli/tree_json.rs`: the three keys.
- `www/generate-facts.sh`: the three files, sliced off `cli.json`.
- `www/utils/pack-tag-notes.typ`: one note per tag.
- `www/content/hooks.typ`, `www/content/require-a-task-shape.typ` and
  `www/content/concepts.typ`: each renders its table from the fact.
- `.just/scripts/check-doc-facts.sh`: three arms, each a set difference in both
  directions.

== Out of scope

- A tag a project declares. Only the built-in packs are a fact.
- The `[tasks.tags] allowed` list. It is the project's own config, and
  `mt config show --resolved` prints it.

== Dogfood

This repo's `/hooks/`, `/require-a-task-shape/` and `/concepts/` pages are the
three the task fixes, and `just check` runs all three arms on every commit.

== Goals

+ #Helps(maintainer, to: match-docs-to-code)[each table renders the constant or the pack literal the code reads, and a gate fails when either side gains a name].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, break-rather-than-hoard).
