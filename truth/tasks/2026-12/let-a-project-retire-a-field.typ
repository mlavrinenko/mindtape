#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Let a project retire a field",
  x-kind: "feat",
  priority: ice(
    impact: 4,
    confidence: 0.9,
    ease: 5,
  ),
  difficulty: 4,
  tags: ("mt", "stateful"),
  assignee: "agent",
  status: proposed(2026, 12, 1),
)

== AS-IS

A project has no way to retire a field, and an old task file stops reading.

+ 🔴 `crates/mindtape/src/model/mod.rs` accepts a marker key only when the core names it or it starts with `x-`.
+ 🔴 `crates/mindtape/src/config/field_names.rs:40` refuses `[tasks.fields.<name>]` for any other name.

```
$ mt check
error: tasks/a.typ:6:3: unexpected argument: old
error: 1 problem in 1 task
```

`remove-kind-from-the-rust-core` turns `kind:` into that same refusal, across 1206 task files.

== TO-BE

- 🟢 `[tasks.retired] fields = ["kind"]` makes `mt` skip the name.
- 🟢 A task file that writes `kind:` reads, and `mt check` doesn't report it.
- 🟢 `mt ls --columns kind` refuses the name, because a retired field has no column.
- 🟢 `mt set kind=fix` refuses the name, because a retired field is history.
- 🟢 `mt add` never asks for the name, even when a template mentions it.
- 🟢 A name in `[tasks.retired] fields` that the core also names is a config problem, so a project can't retire `title`.

```
$ mt config show --resolved | grep -A2 'tasks.retired'
[tasks.retired]
fields = ["kind"]
```

== Changes

- `crates/mindtape/src/config/tasks.rs`: add the `retired` table.
- `crates/mindtape/src/model/mod.rs`: skip a retired name in the marker.
- `crates/mindtape/src/config/field_names.rs`: accept a retired name in `[tasks.fields]`.
- `crates/mindtape/src/model/writable.rs`: refuse a retired name on the write path.
- `www/content/config.typ`: document the key.

== Alternatives

- `[tasks.ignore] fields = [...]`: reads as what `mt` does, rather than what happened to the field.
- `[tasks.retired-fields]`: the same list under a longer key, with no room for a second key beside it.
- `retired = true` inside `[tasks.fields.kind]`: keeps the field declared, and `mt add` and `mt ls` still see it.

== Rollback

Revert the commit. A project that wrote `[tasks.retired]` gets an unknown-table refusal, and every task file keeps its shape.

== Out of scope

- A filter that reads a retired name. `mt ls 'kind == "fix"'` refuses it, and a project rewrites the filter to `x-kind`.
- A migration that rewrites the task files. `migrate-the-backlog-to-x-kind` carries our own backlog.

== Dogfood

The product owner ruled that a project owns its policy, and that an old task file is history rather than a defect. The allowlist is the project's own statement of what it retired.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project retires a field with one config line].
+ #Helps(adopter, to: keep-plain-files)[an old task file keeps its shape].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, explain-itself, keep-changes-safe, match-docs-to-code).
