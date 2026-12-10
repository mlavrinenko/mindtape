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
  status: done(2026, 12, 10),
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

- `crates/mindtape/src/config/rm.rs`: delete `RmStrategy` and `RetireConfig`, keep `RmConfig.default_filter`, and drop the `retire` field from `Config`. `crates/mindtape/src/config/mod.rs`, `crates/mindtape/src/lib.rs` and `crates/mindtape/src/config/semantic.rs` drop the re-exports and the `retire.status` check with them.
- `crates/mindtape-cli/src/cmd/rm/mod.rs`: doesn't read a strategy, and runs the one plan. `tombstones` mints per referenced file and maps an unrecoverable one to `None`.
- `crates/mindtape-cli/src/cmd/rewrite.rs`: the moved walk, with `Retarget::Tombstones` reading a map from task id to `Option<Swhid>` so one survivor gets one spliced source. A stripped markup call takes its `#` with it, and the survivor keeps a clean source. `crates/mindtape-cli/src/cmd/rm/gitless/` goes whole: `retire_plan`, `unlink_plan`, `reject_diag`, `resolve_strategy`, `redact_git_error` and `no_repository` with it. `print_commit_hint` moves to `crates/mindtape-cli/src/cmd/rm/report.rs`.
- `crates/mindtape-cli/src/cmd/mv.rs`: read the moved walk.
- `crates/mindtape-cli/tests/it/rm_e2e/`: drop the retire, unlink and reject fixtures, and add the tracked-mints, untracked-strips and mixed-batch cases.
- `crates/mindtape-cli/src/cmd/rm/`: `gitless_retire_tests.rs` goes, `gitless_tests.rs` becomes `referrers_tests.rs`, and `tests.rs`, `cli_tests.rs` and `ask_tests.rs` drop their strategy and retire cases.
- `schema/**`: regenerate, with `config-show` at version 13.
- `.mindtape/config.toml`: drop `[rm] strategy` and `[retire]`. This repo writes neither, so nothing changes.
- `www/content/**`, `skills/**`: migrate. `examples/**` writes neither key.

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
