#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  x-kind: "fix",
  title: "Keep sibling links when removing a task",
  x-assignee: "agent",
  tags: ("stateless", "found"),
  links: (
    (
      task: "use-evaluated-links-to-locate-edits-in-project-helpers.typ",
      kind: "surfaced-by",
      note: none,
    ),
  ),
  status: proposed(2026, 12, 19),
)

== AS-IS

+ Outside Git, create `gone.typ` and `keep.typ`. In a third task, use `links: edge("depends-on", "gone.typ", "keep.typ")`.
+ Run `mt rm --yes gone`. The third task loses both links.

== TO-BE

Keep the link to keep.typ. If removing only one target would require guessing, refuse before removing the file or changing its referrers. Test the shared planner in crates/mindtape-cli/src/cmd/rewrite.rs with a surviving target and one that needs a history pointer.

== Environment

mt 0.6.0 on Linux x86_64, outside Git.

== Out of scope

Keep link declarations and history lookup unchanged.

