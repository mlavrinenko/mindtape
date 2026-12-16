#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: slot(
    "title",
    prompt: "What should contributors be able to do?",
    example: "Check the examples before a commit",
  ),
  x-kind: "dx-change",
  x-assignee: slot("x-assignee", default: "agent"),
  tags: slot("tags", kind: "list", default: ()),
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
  prompt: "Explain each benefit or cost. Group the other goals under Neutral.",
  example: ```typ
  + #Helps(maintainer, to: keep-changes-safe)[because an incorrect example fails before commit].
  + #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, match-docs-to-code, break-rather-than-hoard).
  ```,
)
