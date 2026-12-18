#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  x-kind: "fix",
  title: "Refuse an ambiguous task header edit",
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

+ Copy `examples/own-kind`. Before the show rule, add `#let unused = task.with(title: "Unused")`.
+ Run `mt wip feature-export-the-report`. It reports success and edits the unused binding. The listing still shows `todo`.

== TO-BE

Refuse an ambiguous header edit without changing the source. Never report a successful flip when the task still has the old status. Check a single direct header and an unused binding before the real header.

== Environment

mt 0.6.0 on Linux x86_64.

== Out of scope

Keep read commands and the Typst language unchanged. Do not infer the meaning of arbitrary wrappers.

