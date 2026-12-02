#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Show a project declaring its own kind",
  x-kind: "fix",
  priority: ice(
    impact: 4,
    confidence: 0.85,
    ease: 7,
  ),
  difficulty: 2,
  tags: ("mt", "www", "stateless"),
  assignee: "agent",
  status: proposed(2026, 12, 1),
)

== AS-IS

The docs present `kind` as a core field, and a project with its own term has no example.

+ 🔴 `www/content/schema.typ` lists `kind` among the fields a task carries, with no word on what a project does when its own term differs.
+ 🔴 No example declares an `x-` field that `mt add` asks for, a filter reads, a commit rule reads and a filename template resolves.
+ 🔴 The config page says `x-` fields exist and never says one behaves like a core field.

```
$ grep -rn 'x-kind' www/content/ examples/ | wc -l
0
```

== Environment

- `mt` built from `main` at `d3fdb9ba`, on Linux.
- `examples/named-sets`, which declares `[tasks.fields.kind]` with an enum.

== TO-BE

- 🟢 An example declares `x-kind` and shows the four readers reaching it.
- 🟢 `www/content/schema.typ` says why both exist: `kind` is a vocabulary every project shares, and `x-kind` is one project's own term.
- 🟢 `www/content/config.typ` points at the example.

```
$ grep -rn 'x-kind' examples/ | head -3
examples/own-kind/.mindtape/config.toml:12:[tasks.fields.x-kind]
examples/own-kind/.mindtape/config.toml:13:type = { type = "string", enum = ["feature", "chore"] }
examples/own-kind/.mindtape/config.toml:14:required = "!terminal"
```

== Changes

- `examples/own-kind/.mindtape/config.toml`: the field, its enum and its required rule.
- `examples/own-kind/tasks/`: one task carrying `x-kind`.
- `www/content/schema.typ`: the two vocabularies, and the example.
- `www/content/config.typ`: a pointer at the example.

== Out of scope

- The model change. `move-kind-out-of-the-rust-core` carries it, and this task reads `x-kind` through the ordinary field path either way.

== Dogfood

`kind` served adopters: one vocabulary every project shares. `x-kind` serves maintainers: a project's own term, with the same treatment. A maintainer reading the docs should see both and know which one to reach for.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project declares its own fields and sees them work].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
