#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Retire `kind` from the core",
  x-kind: "milestone",
  priority: ice(
    impact: 6,
    confidence: 0.85,
    ease: 3,
  ),
  difficulty: 6,
  tags: ("mt", "stateful"),
  assignee: "agent",
  status: proposed(2026, 12, 1),
)

== AS-IS

The Rust core hardcodes one field, and a project can't replace it with its own term.

+ 🔴 `crates/mindtape/src/model/mod.rs:255` stores `kind` in `Task.kind`, not in `Task.extras`.
+ 🔴 `crates/mindtape/src/config/field_names.rs:109` refuses any type but a string atom for it.
+ 🔴 `crates/mindtape/src/import_map/enum_fields.rs:13` and `crates/mindtape/src/template/add_slots.rs:96` name it by hand.
+ 🔴 A project with its own term declares `x-kind` and gets a field the core never mentions, with no example showing it works the same way.

```
$ grep -n 'pub kind' crates/mindtape/src/model/mod.rs
(no output)
```

== TO-BE

- 🟢 `kind` reads through the ordinary field path: `mt add` asks for it when the config marks it required, a filter reads it, a commit rule reads it, and a filename template resolves it.
- 🟢 A project that declares `x-kind` gets the same four readers.
- 🟢 The docs say why both exist: `kind` is a vocabulary every project shares, and `x-kind` is one project's own term.

```
$ grep -rn 'check_kind\|slots("kind")' --include='*.rs' crates/mindtape/src/ | wc -l
0
```

No reader names `kind` by hand, and `Task` carries no `kind` field.

== Changes

- `truth/tasks/2026-12/move-kind-out-of-the-rust-core.typ`: the model change.
- `truth/tasks/2026-12/drop-the-kind-special-cases.typ`: the two readers that name it.
- `truth/tasks/2026-12/show-a-project-declaring-its-own-kind.typ`: the replacement, worked end to end.
- `truth/tasks/2026-12/resolve-a-field-in-a-filename-template.typ`: the template reader.

== Rollback

Revert the child commits in reverse order. A task file keeps `kind:` in its marker, and the reverted reader picks the value back up. Every file on disk keeps its shape.

== Out of scope

- A migration for a project that relied on `kind` being core. File it once the shape of the break shows.

== Dogfood

`kind` served adopters: one vocabulary every project shares, and a task reads the same in any repo. `x-kind` serves maintainers: a project's own term, with the same treatment. The core should carry neither.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project declares its own fields, and the core names none].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
