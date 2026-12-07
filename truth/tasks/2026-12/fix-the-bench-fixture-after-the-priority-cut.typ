#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Fix the bench fixture after the priority cut",
  x-kind: "fix",
  x-priority: (impact: 2, confidence: 0.9, ease: 5),
  x-difficulty: 1,
  tags: ("tooling", "stateless"),
  x-assignee: "agent",
  status: done(2026, 12, 7),
  links: depends-on("cut-priority-from-the-core.typ"),
)

== AS-IS

The benchmark fixture still writes the retired core field, so `mt ls` in it fails and the instruction gate cannot run.

+ 🔴 `crates/mindtape/benches/fixture/config.toml:64` declares `[tasks.priority]` with `framework = "ice"` and `allow-manual = false`.
+ 🔴 `crates/mindtape/benches/fixture.rs:120` writes `priority: ice(...)` on every generated task.
+ 🔴 `crates/mindtape/benches/load.rs:62` and `:80`, and `instructions.rs:42`, filter on `priority >= 3`.

```
$ cd target/bench/tasks-100 && mt ls
error: .mindtape/config.toml:64:8: can't parse config: unknown field `priority`, expected one of `roots`, `derive-tags`, `emit-imports`, `status`, `fields`, `retired`, `schema`, `estimate`, `tags`, `body`, `id`, `naming`, `links`, `recur`, `rules`, `collectors`, `waits`, `comments`
```

== Environment

`crates/mindtape/benches/fixture/config.toml` and `fixture.rs`, on `main` after `cut-priority-from-the-core`.

== TO-BE

- 🟢 The fixture config extends `mindtape:ice`, the same one-line adoption the flagship uses.
- 🟢 Every generated task writes `x-priority: (impact: ..., confidence: ..., ease: ...)`.
- 🟢 The bench filters read `derived.priority`.
- 🟢 `mt ls` and `mt check` pass in a generated fixture.
- 🟢 `just bench::instructions` passes, with each ceiling re-measured against the new fixture.

```
$ cd target/bench/tasks-100 && mt ls
SLUG#  STATUS    READY    TITLE           FILE
94c    wip       ready    Bench task 8    tasks/task-00008.typ
...
$ mt check
ok: 100 tasks
```

== Changes

- `crates/mindtape/benches/fixture/config.toml`: replace `[tasks.priority]` with `extends = ["mindtape:ice"]`.
- `crates/mindtape/benches/fixture.rs`: write `x-priority: (...)` instead of `priority: ice(...)`.
- `crates/mindtape/benches/load.rs` and `instructions.rs`: filter on `derived.priority`.
- `crates/mindtape/benches/instructions.rs`: re-measure the three ceilings.

== Out of scope

- The core cut and the docs. `cut-priority-from-the-core` and `cut-the-priority-docs` carry them.
- A gate that runs the benches. `just check` does not run `bench::instructions`.

== Dogfood

The benchmark measures the load path a real project pays. A fixture that writes a retired field doesn't measure that path, and the instruction gate that guards it cannot run.

== Goals

+ #Helps(maintainer, to: keep-changes-safe)[the instruction gate runs against the shape the cut leaves].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, match-docs-to-code, break-rather-than-hoard).
