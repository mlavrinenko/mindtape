#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Run a hook's `before` and `after` per task",
  x-kind: "refactor",
  x-priority: (
    impact: 6,
    confidence: 0.9,
    ease: 6,
  ),
  x-difficulty: 2,
  tags: ("mt", "stateful"),
  x-assignee: "agent",
  status: proposed(2026, 12, 9),
)

== AS-IS

Every hook list carries the name `actions`, which says what runs but not when.

+ Read the two `[[on.flip]]` entries in `.mindtape/config.toml:434`.
+ 🔴 The list is `actions`, so a reader cannot tell whether it runs before or after the write.
+ 🔴 `after` runs once per `mt flip`, however many tasks landed, so a per-task action cannot live there.

== TO-BE

- 🟢 Every hook array has `before` and `after`, and both run once per task.
- 🟢 `mt flip` revalidates after `after`. The check then sees what `after` wrote.
- 🟢 `mt add` runs `after` once it writes the file, and `mt rm` once it deletes the file.

```toml
[[on.flip]]
when = 'into("done")'
before = [{ run = "just check", gate = true }]
after = [{ run = "just fmt" }]
```

== Changes

- `crates/mindtape/src/config/hooks/mod.rs`: rename `FlipHook.actions` to `before`, and `HookFields::parts` to return it.
- `crates/mindtape/src/config/add_hooks.rs`: rename `AddHook.actions` to `before`, and add `after`.
- `crates/mindtape/src/config/hooks/rm.rs`: rename `RmHook.actions` to `before`, and add `after`.
- `crates/mindtape/src/config/hooks/validate.rs`: check both lists, and keep `gate` out of `after`.
- `crates/mindtape-cli/src/cmd/flip/hooks.rs`: run `after` per landed task, not once per batch.
- `crates/mindtape-cli/src/cmd/flip/mod.rs`: revalidate after `after`.
- `crates/mindtape-cli/src/cmd/add/`: run `after` after the write.
- `crates/mindtape-cli/src/cmd/rm/`: run `after` after the delete.
- `schema/`: regenerate.
- `.mindtape/config.toml`: rename `actions` to `before`.
- `www/content/`, `examples/`, `skills/`: migrate.

== Rollback

Revert the commit and rename `before` back to `actions` in every config. A config that keeps `before` fails to load with an unknown key.

== Out of scope

- The `dir` action. A separate task adds it to `after`.

== Dogfood

This repo's two `[[on.flip]]` hooks rename `actions` to `before`, and `refresh-the-task-arms` runs once per landed task instead of once per command.

== Goals

+ #Helps(adopter, to: explain-itself)[`before` and `after` say when a hook runs. The config then reads without a doc lookup].
+ #Helps(maintainer, to: break-rather-than-hoard)[the rename updates every caller and doesn't leave an `actions` spelling].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, match-docs-to-code).
