#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Fit the Naming section under the AGENTS.md cap",
  x-kind: "fix",
  priority: ice(
    impact: 4,
    confidence: 0.95,
    ease: 8,
  ),
  difficulty: 1,
  tags: ("mt", "docs", "gating", "stateless"),
  assignee: "agent",
  status: done(2026, 12, 1)[the Naming section landed over the cap],
)

== AS-IS

`AGENTS.md` runs 313 bytes past its cap, and `just lint::size` fails on `main`.

+ 🔴 `docs/src/agents.typ` gained a Naming section, and the rendered `AGENTS.md` grew to 5913 bytes against a 5600-byte cap.
+ 🔴 `.config/linecop.yaml` caps `./AGENTS.md` at 5600 bytes and says never to raise the number.
+ 🔴 Every gate run on `main` stops at `lint::size`, so nothing lands until the file fits.

```
$ just lint::size
--- ./AGENTS.md: 5913 bytes (max_bytes: 5600, +313 over)
```

== Environment

- `mt` built from `main` at `06c2e71d`, on Linux.
- `docs/src/agents.typ`, the source `just docs md` renders into `AGENTS.md`.

== TO-BE

- 🟢 `AGENTS.md` fits its 5600-byte cap.
- 🟢 A user-facing name stays a design decision, and an agent brings it to the product owner before writing it.
- 🟢 Every other rule in the file survives.

```
$ just lint::size
All files within size limits.
```

== Changes

- `docs/src/agents.typ`: the Naming section and five paragraphs tightened, with no rule dropped.
- `AGENTS.md`: regenerated through `just docs md`.

== Out of scope

- Raising the cap. `.config/linecop.yaml` forbids it.

== Dogfood

The product owner ruled that every agent session loads `AGENTS.md` whole, so its length is a budget. A section that lands over the cap blocks every other change, and the fix belongs in the same pass as the section.

== Goals

+ #Helps(maintainer, to: keep-changes-safe)[a gate that fails on `main` blocks every change behind it].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, match-docs-to-code).
