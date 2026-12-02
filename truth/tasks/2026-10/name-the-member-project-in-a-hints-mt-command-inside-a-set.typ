#import "@local/mindtape:0.3.0": *
#import "/truth/lib.typ": *

#show: task.with(
  title: "Name the member project in a hint's mt command inside a set",
  x-kind: "dev",
  priority: ice(
    impact: 3,
    confidence: 0.9,
    ease: 6,
  ),
  difficulty: 3,
  estimate: (src-files: 5),
  tags: ("found", "cli"),
  x-goals: (
    product: (
      readable-tasks: neutral,
      implementable-tasks: neutral,
      enforced-practice: neutral,
      cheap-adoption: helps[a reader inside a set can copy a hint and run it as printed],
      typst-over-markdown: neutral,
      plain-files: neutral,
    ),
    process: (
      sound-codebase: neutral,
      docs-match-code: neutral,
    ),
  ),
  assignee: "agent",
  status: done(2026, 10, 19),
)

== AS-IS

+ Running `mt @work check` over a set whose member has a misspelled status helper
+ 🔴 #raw("crates/mindtape-cli/src/diag/hint.rs"): Inside `mt @set check`, a hint that cites an `mt` command prints it without the member's `@name`, so running it from the set's directory doesn't reach the project the error came from

```
$ mt @work check
error: tasks/draft-the-release-notes.typ:4:11: unknown variable: finishd
hint: run mt flip --list to see the statuses
note: project: blog
error: 1 of 2 projects failed
```


This fell outside the task that surfaced it, so I filed it here rather than
leave it in a closing report no one rereads. It belongs in
#raw("crates/mindtape-cli/src/diag/hint.rs").

== TO-BE

- 🟢 Inside `mt @work check`, the hint for the blog member reads `hint: run mt @blog flip --list to see the statuses`.
- 🟢 Every hint that cites a project-scoped `mt` command gets the member's `@name` the same way, from one place, not hint by hint.
- 🟢 Outside a set, hints stay the same.


== Changes

- `crates/mindtape-cli/src/diag/hint.rs`: `Diag::in_member` puts the member's `@name` into every project command its hints name and adds `note: project: <name>`, and `Command::mt_global()` builds a command that stays bare.
- `crates/mindtape-cli/src/project_set.rs`: pass a member's config warnings and load problems through `Diag::in_member`, in place of `project_note`.
- `crates/mindtape-cli/src/cmd/check/set.rs`: the same for a member's findings and its failure.
- `crates/mindtape-cli/src/cmd/ls/set.rs`: the same for a member that fails to list.
- `crates/mindtape-cli/src/cmd/install/hint.rs`: build `mt install` with `Command::mt_global()`.


== Rollback

- Revert the five files.


== Out of scope

- Hints that name a global command such as `mt install`, which take no `@name`.
- The held-back warning's `mt @<name> allow`, which `held_back_warning` builds by hand: `route-the-held-back-allow-hint-through-diag-in-member.typ`, since five files are this difficulty's cap.


== Dogfood

Not applicable, this repo is one project, not a set.
