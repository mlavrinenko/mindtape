#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Move a task into a folder from `[[on.flip]]`",
  x-kind: "feat",
  x-priority: (
    impact: 7,
    confidence: 0.9,
    ease: 4,
  ),
  x-difficulty: 3,
  tags: ("mt", "stateless"),
  x-assignee: "agent",
  status: proposed(2026, 12, 9),
  links: depends-on(
    "run-a-hooks-before-and-after-per-task.typ",
    "give-mt-rm-one-behavior.typ",
  ),
)

== AS-IS

A project that archives a closed task has no hook to move the file. The core carries `[retire] rename` instead.

+ Read `crates/mindtape/src/config/rm.rs:49`.
+ 🔴 `RetireConfig.rename` moves the file into a sibling folder, and only `mt rm` reads it.
+ 🔴 `[[on.flip]]` can run a command but cannot move the file, so a project cannot archive on a flip.

== TO-BE

- 🟢 `after = [{ dir = ".archive" }]` moves the task file into `<project>/.archive/`, keeping its name.
- 🟢 `mt` repoints every inbound edge to the new relative path.
- 🟢 A destination outside every task root takes the task off the board: the edges repoint to a SWHID, else `mt` strips them.
- 🟢 `dir` is `after`-only, takes the date macros, and the first matching hook's `dir` wins.

```toml
[[on.flip]]
when = "into_terminal()"
after = [{ dir = ".archive" }]
```

== Changes

- `crates/mindtape/src/config/hooks/mod.rs`: add `dir` to `FlipAction`, refuse it outside `after`, and check the template in `validate.rs`.
- `crates/mindtape-cli/src/cmd/flip/hooks.rs`: run the move after the write.
- `crates/mindtape-cli/src/cmd/rewrite.rs`: add `Retarget::Path`, which computes the relative path from each referrer.
- `crates/mindtape-cli/src/cmd/flip/move.rs`: the move plan, reusing the inbound walk.
- `schema/**`: regenerate.
- `www/content/**`: document the action.

== Alternatives

- A `move` key beside `when`: one more key for one action, and `[[on.add]]` already spells it `dir`.
- A `--archive` flag on `mt flip`: a flag for a policy the config should own.

== Out of scope

- `dir` on `[[on.add]]`. It stays where it is.
- A `derive` form for `dir`. A static template with the date macros is enough.

== Dogfood

This repo keeps its done tasks in the month folder, so it doesn't write a `dir` hook. The action is for a project that archives.

== Goals

+ #Helps(adopter, to: keep-the-engine-agnostic)[the archive behavior is a hook a project writes, not a strategy in the core].
+ #Helps(adopter, to: adopt-in-one-line)[a pack carries the archive hook, and a repo takes it with one line].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
