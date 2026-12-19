#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  x-kind: "fix",
  title: "Verify evaluated task edits before writing",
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

+ Give a task a title and a later spread that supplies the old title. Run `mt set a title=New`.
+ The command reports success but the spread wins. A review date can fail the same way.
+ Outside Git, let one helper emit edges to its literal argument and another task. Run `mt rm --yes` on the first target. Both edges disappear.
+ Put an unused `every` call before the active rule. `mt recur` can advance the unused count.

== TO-BE

Compare the evaluated candidate with the intended change before writing. Cover field, review, status, link, recurrence and removal edits. Reject a lost sibling or ignored change without touching the affected files. Test ordinary edits too. Reuse the evaluation in `pre_write` where it exists.

== Environment

`mt 0.6.0` on Linux x86_64.

== Out of scope

Changing which files belong to the project, a second parser or a new crate.
