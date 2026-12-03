#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Prefer code purity over backwards compatibility",
  x-kind: "docs",
  priority: ice(
    impact: 5,
    confidence: 0.9,
    ease: 7,
  ),
  difficulty: 2,
  tags: ("mt", "docs", "stateless"),
  assignee: "agent",
  status: done(2026, 12, 3),
)

== AS-IS

No goal or agent instruction says which way to break a tie between a clean core and an old file.

+ 🔴 `truth/process-goals.typ` carries two goals, and neither answers a compatibility question.
+ 🔴 `docs/src/agents.typ` says how a name reaches the product owner, and says nothing about a break.
+ 🔴 A session that meets an old spelling in a task file has to guess whether to keep it or retire it.

```
$ grep -rn 'compatib\|backwards' truth/process-goals.typ docs/src/agents.typ
(no output)
```

== TO-BE

- 🟢 A goal `break-rather-than-hoard` in `truth/process-goals.typ` says the project is pre-1.0, and a clean core beats an old file.
- 🟢 The goal gives an old spelling one home. A terminal task keeps it through `[tasks.retired]`, and an open task migrates.
- 🟢 `AGENTS.md` carries the goal through `just docs md`, and fits its cap.
- 🟢 Every open task rates the new goal.

```
$ grep -n 'compatib' AGENTS.md
```

== Source of truth

- `truth/process-goals.typ`: the goal, its acid test and its id.
- `truth/goal-calls.typ`: the binding every task writes.
- `docs/src/agents.typ`: the sentence an agent reads, if the goal alone doesn't carry it.

== Changes

- `truth/process-goals.typ`: the goal.
- `truth/goal-calls.typ`: the binding every task uses.
- `docs/src/agents.typ`: the sentence, and the paragraphs that make room under the cap.
- `AGENTS.md`: regenerated through `just docs md`.
- `truth/tasks/**`: every open task rates the new goal once.

== Out of scope

- A gate that refuses a compatibility shim. This task records the ruling, not a check.

== Dogfood

The product owner ruled pre-1.0, and picked the name `break-rather-than-hoard`. An old spelling survives on a terminal task through the project's list, and an open task migrates.

== Goals

+ #Helps(maintainer, to: match-docs-to-code)[a session settles a compatibility question without asking].
+ #Helps(maintainer, to: break-rather-than-hoard)[the ruling gives an old spelling one home].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe).
