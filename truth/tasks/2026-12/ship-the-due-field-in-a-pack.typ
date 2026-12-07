#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Ship the due field in a pack",
  x-kind: "feat",
  x-priority: (impact: 3, confidence: 0.9, ease: 5),
  x-difficulty: 3,
  tags: ("mt", "stateful"),
  x-assignee: "agent",
  status: proposed(2026, 12, 7),
  links: depends-on("migrate-the-backlog-to-x-due.typ"),
)

== AS-IS

A project adopting the flagship's due-date practice copies four blocks from the docs.

+ 🔴 `crates/mindtape/src/packs/tasks.toml` declares `x-kind` and the body rules, not `x-due`.
+ 🔴 `crates/mindtape/src/packs/dogfood.toml` carries the flagship's own sections, not the listing policy.
+ 🔴 `www/content/priority.typ` shows the one-line adoption for a score, and no page shows it for a date.

```
$ mt config show --resolved | grep -A2 'tasks.fields.x-due'
# no output
```

== TO-BE

- 🟢 A pack declares `[tasks.fields.x-due]` with `type = "date"`, `noun`, `examples` and the overdue `display` rule.
- 🟢 The pack declares `[ls.columns.x-due]`. A project that needs the date in its default order adds `x-due` to `[ls] default-sort`.
- 🟢 The pack declares `[tasks.recur] due-field = "x-due"`.
- 🟢 `extends = ["mindtape:dates"]` gives a project the whole practice in one line.
- 🟢 A project overrides the color or the column, and sets its own sort, in its own layer.
- 🟢 The pack page lists the field, the column and the anchor.

```toml
extends = ["mindtape:dates"]
```

```
$ mt ls --columns title,x-due
TITLE                    X-DUE
Ship the login redirect  2026-12-31
```

== Changes

- `crates/mindtape/src/packs/dates.toml`: the new pack.
- `crates/mindtape/src/config/pack_registry.rs`: register the pack.
- `www/content/packs/built-in.typ`: list the pack.
- `www/generated/packs/dates.toml`: regenerate.
- `examples/api-service/.mindtape/config.toml`: add `mindtape:dates` to the existing `extends` array at `:6`, and drop the `[tasks.fields.x-due]` block the migration added.

== Alternatives

- Put the field in `mindtape:tasks`: the pack is the task body shape, and a listing policy is a different practice.
- Put the field in `mindtape:dogfood`: the pack is the flagship's own sections, and a due date is a general practice.
- A `mindtape:due` pack: names the field rather than the practice, and a second date field would need a second pack.

== Rollback

Revert the commit. The pack leaves the registry, and a config that extended it fails to load. A project that copied the blocks keeps them.

== Out of scope

- The core cut. `cut-due-from-the-core` carries it.
- The docs. `cut-the-due-docs` carries the pages.
- A second date field. The pack carries `x-due` alone.

== Dogfood

The flagship's own config declares `x-due` directly, because it also carries the goal block and the actor dictionary. The pack is for a project that needs the practice without the flagship's local policy.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[one line gives a project the due-date practice].
+ #Helps(adopter, to: keep-the-engine-agnostic)[the field, the column, the sort and the anchor are config].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
