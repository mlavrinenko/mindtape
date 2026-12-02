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
  status: proposed(2026, 12, 1),
)

== AS-IS

No goal or agent instruction says which way to break a tie between a clean core and an old file.

+ 🔴 `truth/goals.typ` carries ten goals, and none of them answers a compatibility question.
+ 🔴 `docs/src/agents.typ` says how a name reaches the product owner, and says nothing about a break.
+ 🔴 A session that meets an old spelling in a task file has to guess whether to keep it or retire it.

```
$ grep -rn 'compatib\|backwards' truth/goals.typ docs/src/agents.typ
(no output)
```

== TO-BE

- 🟢 A goal says the project is pre-1.0, and that a clean core beats an old file.
- 🟢 The goal says how an old spelling survives: a project declares it retired, and `mt` ignores it.
- 🟢 `AGENTS.md` carries the goal through `just docs md`, and fits its cap.

```
$ grep -n 'compatib' AGENTS.md
```

== Source of truth

- `truth/goals.typ`: the goal, its acid test and its id.
- `docs/src/agents.typ`: the sentence an agent reads, if the goal alone doesn't carry it.

== Changes

- `truth/goals.typ`: the goal.
- `docs/src/agents.typ`: the sentence, and the paragraphs that make room under the cap.
- `AGENTS.md`: regenerated through `just docs md`.

== Out of scope

- A gate that refuses a compatibility shim. This task records the ruling, not a check.

== Dogfood

The product owner ruled that the project is pre-1.0, and that code purity beats backwards compatibility. An old spelling survives through a project's own allowlist, rather than through the core.

== Goals

+ #Helps(maintainer, to: match-docs-to-code)[a session settles a compatibility question without asking].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe).
