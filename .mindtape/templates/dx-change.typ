#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  x-kind: "dx-change",
  title: slot(
    "title",
    prompt: "What should contributors be able to do?",
    example: "Check the examples before a commit",
  ),
  x-assignee: slot("x-assignee", default: "agent"),
  tags: slot(
    "tags",
    kind: "list",
    default: (),
    prompt: "No persistent state? Add `stateless`. Otherwise, under Rollback, number how to restore the previous state and how to verify it before `mt wip`.",
    example: ("mt", "stateless"),
  ),
  links: slot("links", kind: "links", default: ()),
)

== AS-IS

#slot(
  "as-is",
  kind: "raw",
  prompt: "What gets in the way?",
  example: "A stale example passes the commit hook.",
)

== TO-BE

#slot(
  "to-be",
  kind: "raw",
  prompt: "What should happen instead?",
  example: "The hook reports the first mismatch and refuses the commit.",
)

== Goals

#slot(
  "goals",
  kind: "raw",
  required: true,
  prompt: "Explain each benefit or cost. Count the remaining goals with Neutral(n).",
  example: ```typ
  + #Helps(maintainer, to: keep-changes-safe)[because an incorrect example fails before commit].
  + #Neutral(10).
  ```,
)
