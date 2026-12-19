#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  x-kind: "fix",
  title: "Validate moves and removals against the resulting task set",
  x-assignee: "agent",
  tags: ("stateless", "found"),
  links: (
    (
      task: "refuse-an-ambiguous-task-header-edit.typ",
      kind: "surfaced-by",
      note: none,
    ),
  ),
  status: proposed(2026, 12, 19),
)

== AS-IS

+ Rename the only task under a rule that requires exactly one task. The check sees two. A self edge can still point at the old name.
+ Remove a task that another rule counts. A deletion without referrer edits can break the rule.
+ Move a task out of the roots after a flip. The check still counts it. A batch can use stale statuses.

== TO-BE

Check the real before and after sets for moves, archiving and deletion. Check self edges, helper notes and a title from a relative read. Distinguish stale status from new values in a batch. Verify refusals before the move or deletion and test the resulting tree with `mt check`.

== Environment

`mt 0.6.0` on Linux x86_64.

== Out of scope

Rolling back a status change that landed before an after hook.
