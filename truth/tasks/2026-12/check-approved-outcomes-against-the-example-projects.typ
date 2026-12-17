#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  x-kind: "dx-change",
  title: "Check approved outcomes against the example projects",
  x-assignee: "agent",
  tags: ("stateless",),
  links: (),
  status: done(2026, 12, 18),
)

== AS-IS

Reviewers read patch headers instead of the expected result. The verifier parses Typst as text and misses changes to tasks and config. Closing a change skips verification.

== TO-BE

Review the desired example files in TO-BE. Read their values with Typst. Check the project and its output on an isolated copy. Reject a wrong result before closing and a different staged change at commit.

== Goals

+ #Helps(
    maintainer,
    to: keep-changes-safe,
  )[because the approved example runs before closure.]
+ #Helps(
    adopter,
    to: beat-markdown,
  )[because Typst exports the expected files as values.]
+ #Neutral(9).

== Out of scope

Keep this check in the project, outside the shared task library.
