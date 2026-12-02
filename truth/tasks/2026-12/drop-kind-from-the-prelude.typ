#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Drop `kind` from the prelude",
  x-kind: "fix",
  priority: ice(
    impact: 5,
    confidence: 0.85,
    ease: 4,
  ),
  difficulty: 4,
  tags: ("mt", "stateful"),
  assignee: "agent",
  status: proposed(2026, 12, 1),
)

== AS-IS

The prelude accepts `kind:` as a core argument, and a project cannot turn it off.

+ 🔴 `lib/prelude.typ` declares `kind` beside `title`, `status` and `priority`, so every task file may write it.
+ 🔴 A project that declares `x-kind` carries two spellings of one idea, and the prelude knows one of them.
+ 🔴 `crates/mindtape/src/template/mod.rs:225` reads the argument by name.

```
$ grep -n 'kind' lib/prelude.typ | head -3
```

== Environment

- `mt` built from `main` at `9d487f2d`, on Linux.
- `lib/prelude.typ`, the `@local/mindtape` package every task file imports.

== TO-BE

- 🟢 The prelude doesn't know `kind`. A task file writes `x-kind:` instead.
- 🟢 `mt add` asks for `x-kind` when the config marks it required, through the ordinary field path.
- 🟢 A task file that still writes `kind:` reads it as a retired field, through the project's allowlist.

```
$ grep -c 'kind' lib/prelude.typ
0
```

== Changes

- `lib/prelude.typ`: drop the `kind` argument.
- `crates/mindtape/src/template/mod.rs`: drop the argument it reads by name.
- `crates/mindtape/src/template/add_slots.rs`: drop the slot it fills by name.
- `www/content/schema.typ`: `kind` reads as a configured field.
- `CHANGELOG.md`: the break, and the allowlist that softens it.

== Rollback

Revert the commit. A task file keeps `kind:` in its marker, and the reverted prelude accepts it again. Every file on disk keeps its shape.

== Out of scope

- The Rust core. `remove-kind-from-the-rust-core` carries it.
- The backlog. `migrate-the-backlog-to-x-kind` carries it.

== Dogfood

The product owner ruled that the Typst prelude doesn't know a field the core doesn't. An old task file keeps its history through a project's allowlist, rather than through the prelude.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project declares its own fields, and the prelude names none].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
