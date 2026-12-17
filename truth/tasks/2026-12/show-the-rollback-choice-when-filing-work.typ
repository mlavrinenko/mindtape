#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  x-kind: "dx-change",
  title: "Show the rollback choice when filing work",
  x-assignee: "agent",
  tags: ("stateless",),
  links: (),
  status: done(2026, 12, 18),
)

== AS-IS

The form hides the stateless tag. An author writes filler to satisfy the Rollback heading.

== TO-BE

Show the choice in both forms. Refuse a plan on stateless work. Otherwise require numbered steps to restore state and check the result before work starts.

== Goals

+ #Helps(
    adopter,
    to: guide-the-implementer,
  )[because the form tells the author how to recover state.]
+ #Neutral(10).

== Out of scope

Do not execute recovery instructions.
