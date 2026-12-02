#import "@local/mindtape:0.3.0": *
#import "/truth/lib.typ": *

#show: task.with(
  title: "Drop the lock groups that outdatty.yaml no longer declares",
  x-kind: "dev",
  priority: ice(
    impact: 4,
    confidence: 0.9,
    ease: 6,
  ),
  difficulty: 3,
  estimate: (src-files: 2),
  tags: ("found", "tooling"),
  x-goals: (
    product: (
      readable-tasks: neutral,
      implementable-tasks: neutral,
      enforced-practice: neutral,
      cheap-adoption: neutral,
      typst-over-markdown: neutral,
      plain-files: neutral,
    ),
    process: (
      sound-codebase: neutral,
      docs-match-code: helps[a hash in the lock always belongs to a group someone can review],
    ),
  ),
  assignee: "agent",
  status: done(2026, 10, 17),
)

== AS-IS

+ Rebasing a branch that re-recorded cli-docs onto the split, in a scratch clone
+ 🔴 #raw("outdatty.lock"): `outdatty check` passes with lock groups the manifest doesn't declare, and the lock merge driver keeps a dropped group's leaves that the other branch changed. A split or a rename leaves orphan hashes behind.


```
$ comm -23 <(lock groups) <(outdatty.yaml groups)
sweep-dedup
worktree-release-docs
$ git rebase main-sim   # a branch that re-recorded cli-docs
$ grep -A2 '^  cli-docs' outdatty.lock
  cli-docs:
    source:
      crates/mindtape-cli/src/cmd/ls/mod.rs: 3f4a9255…
```


This fell outside the task that surfaced it, so this task files it here rather
than leaving it in a closing report no one rereads. It belongs in
#raw(".just/scripts/outdatty-lock-merge.sh").

== TO-BE

- 🟢 `outdatty.lock` holds only groups that `outdatty.yaml` declares.
- 🟢 A rebase over a split drops the old group's leaves instead of keeping them.


== Changes

- `.just/scripts/outdatty-lock-merge.sh`: drop each group the merged `outdatty.yaml` doesn't declare.
- `outdatty.lock`: remove `sweep-dedup` and `worktree-release-docs`.
- `Justfile`: `outdatty-check` fails on a lock group the manifest doesn't declare, until outdatty reports one itself.


== Rollback

- Revert the script and restore the two lock entries.


== Out of scope

- The lasting orphan check belongs upstream in outdatty, whose `check` could report an undeclared lock group the way it reports an unrecorded dependent. This task files it there. The local check is a stopgap.


== Dogfood

The next group rename in this repo rebases with no orphan left in `outdatty.lock`.

