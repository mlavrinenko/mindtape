#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Bring a user-facing name to the product owner",
  x-kind: "decision",
  priority: ice(
    impact: 5,
    confidence: 0.9,
    ease: 9,
  ),
  difficulty: 1,
  tags: ("mt", "docs", "stateless"),
  assignee: "agent",
  status: done(2026, 12, 1)[recorded in `docs/src/agents.typ`],
)

== AS-IS

An agent picks a user-facing name alone, and the product owner reads it after the code lands.

+ 🔴 `docs/src/agents.typ` says what the project is and where its parts live. It says nothing about who chooses a name.
+ 🔴 A key, flag, command, status, tag or field is a word a person reads and types, and a rename costs a migration.

```
$ grep -n 'Naming' docs/src/agents.typ
(no output)
```

== Environment

- `docs/src/agents.typ`, the source of `AGENTS.md`, on Linux.

== TO-BE

- 🟢 `docs/src/agents.typ` carries a Naming section: a user-facing name is a design decision, and an agent brings it to the product owner with the alternatives and a recommendation before writing it.
- 🟢 `AGENTS.md` carries the same section, through `just docs md`.

```
$ grep -n '## Naming' AGENTS.md
11:## Naming
```

== Changes

- `docs/src/agents.typ`: the Naming section.
- `AGENTS.md`: regenerated.

== Out of scope

- A gate that refuses a new key with no recorded ruling. This task records the practice, not a check.

== Dogfood

The product owner ruled that naming is a design decision and that every user-facing name reaches them before an agent writes it. `[tasks.schema]` and `[tasks.type-defaults]` were both settled that way in one session.

== Goals

+ #Helps(maintainer, to: match-docs-to-code)[the practice a session follows sits in the file every session loads].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe).
