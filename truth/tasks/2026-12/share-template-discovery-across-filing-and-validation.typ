#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  x-kind: "feat",
  title: "Share template discovery across filing and validation",
  x-assignee: "agent",
  tags: ("stateless",),
  links: (
    (
      task: "let-a-project-omit-the-fallback-task-template.typ",
      kind: "implements",
      note: none,
    ),
  ),
  status: proposed(2026, 12, 19),
)

== AS-IS

Template discovery inserts the starter even when a project supplies forms. Filing can load it independently of the listing.

== TO-BE

Use the same available forms for filing, listing, hooks and checks. Run the three approved cases and check a directory pack and an explicit missing name.

== Out of scope

Slot filling and the order of template directories stay unchanged.
