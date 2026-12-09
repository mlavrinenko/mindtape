#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Give `mt rm` one behavior",
  x-kind: "refactor",
  x-priority: (
    impact: 7,
    confidence: 0.9,
    ease: 5,
  ),
  x-difficulty: 2,
  tags: ("mt", "stateful"),
  x-assignee: "agent",
  status: proposed(2026, 12, 9),
)

== AS-IS

The removal command carries four strategies and a retire table, and a project picks one.

+ Read `crates/mindtape/src/config/rm.rs:15`.
+ 🔴 `RmStrategy` names `git-tombstone`, `retire`, `unlink` and `reject`, and `[retire]` adds a status and a folder.
+ 🔴 `crates/mindtape-cli/src/cmd/rm/gitless/` holds 858 lines for the four.

== TO-BE

- 🟢 `mt rm` mints a SWHID when the file is in git history, repoints every inbound edge onto it, then deletes.
- 🟢 Without a SWHID it strips the inbound edges, then deletes.
- 🟢 `[rm] strategy` and `[retire]` leave the config, and `[rm] default-filter` stays.
- 🟢 `[[on.rm]]` stays as the gate before the delete.

```toml
[rm]
default-filter = "terminal"
```

== Changes

- `crates/mindtape/src/config/rm.rs`: delete `RmStrategy` and `RetireConfig`, keep `RmConfig.default_filter`, and drop the `retire` field from `Config`.
- `crates/mindtape-cli/src/cmd/rm/mod.rs`: doesn't read a strategy, and runs the one plan.
- `crates/mindtape-cli/src/cmd/rm/gitless/`: delete `retire_plan`, `unlink_plan`, `reject_diag` and `resolve_strategy`, and move `inbound_rewrites` and `Retarget` to `crates/mindtape-cli/src/cmd/rewrite.rs`.
- `crates/mindtape-cli/src/cmd/mv.rs`: read the moved walk.
- `crates/mindtape-cli/tests/it/rm_e2e/`: drop the retire, unlink and reject fixtures.
- `schema/**`: regenerate.
- `.mindtape/config.toml`: drop `[rm] strategy` and `[retire]`.
- `www/content/**`, `examples/**`, `skills/**`: migrate.

== Rollback

Revert the commit. A config that keeps `[rm] strategy` fails to load with an unknown key, and the fix is to delete the table.

== Out of scope

- The archive behavior. A separate task moves it to `[[on.flip]]` with `dir`.
- `mt rm`'s prompt and `--force`. They stay.

== Dogfood

This repo writes neither `[rm] strategy` nor `[retire]`. The cut doesn't change anything here, and the default filter stays.

== Goals

+ #Helps(adopter, to: keep-the-engine-agnostic)[the removal policy leaves the core, and a project writes it as a hook].
+ #Helps(maintainer, to: break-rather-than-hoard)[four strategies and a table go, and no compatibility shim stays].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
