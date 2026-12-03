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

The core and the pack use `x-kind`. The docs and the declaration rule still trail.

+ 🔴 No docs page says the eight commit-type values are the shared vocabulary and `x-kind` is the field's name.
+ 🔴 `www/content/config.typ` says `x-` fields exist and never says a project must declare one.
+ 🔴 `lib/prelude.typ` accepts any `x-` name, and no config line confirms it.

```
$ grep -n 'pub kind' crates/mindtape/src/model/mod.rs
(no output)
```

== TO-BE

- 🟢 The field the pack declares as `x-kind` reads through the ordinary field path. `mt add` asks for it when the config marks it required, a filter reads it, a commit rule reads it, and a filename template resolves it.
- 🟢 A project that declares an `x-` field and writes it after the declaration gets the same four readers.
- 🟢 The docs say the eight commit-type values are the shared vocabulary, and `x-kind` is the field's name a project declares.
- 🟢 A terminal task keeps a retired `kind:` through `[tasks.retired]`. An open task migrates to `x-kind`.

```
$ grep -rn 'check_kind\|slots("kind")' --include='*.rs' crates/mindtape/src/ | wc -l
0
```

No reader names `kind` by hand, and `Task` carries no `kind` field.

== Changes

- `truth/tasks/2026-12/move-kind-out-of-the-rust-core.typ` and `drop-the-kind-special-cases.typ`: the core and its readers.
- `truth/tasks/2026-12/show-a-project-declaring-its-own-kind.typ` and `refuse-an-undeclared-x-field.typ`: the declaration, worked end to end.
- `truth/tasks/2026-12/let-a-project-retire-a-field.typ` and `drop-kind-from-the-prelude.typ`: the terminal allowance and the prelude 0.6.0.

== Rollback

Revert the child commits in reverse order. The core and the pack name `kind` again, and every file on disk keeps its shape.

== Out of scope

- A migration for a project that relied on `kind` being core. `let-a-project-retire-a-field` carries the terminal allowance. An open task migrates.

== Dogfood

`kind` served adopters: one field name and one vocabulary across repos. After the retirement, the eight commit-type values stay the shared vocabulary, and `x-kind` is the flagship's field name. A project declares its own term, and an open task migrates to it.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project declares its own fields, and the core names none].
+ #Helps(maintainer, to: break-rather-than-hoard)[a terminal task keeps a retired field, and an open task migrates].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, keep-plain-files, beat-markdown, explain-itself, keep-changes-safe, match-docs-to-code).
