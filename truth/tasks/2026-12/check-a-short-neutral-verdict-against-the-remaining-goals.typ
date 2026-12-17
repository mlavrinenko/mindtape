#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  x-kind: "dx-change",
  title: "Check a short neutral verdict against the remaining goals",
  x-assignee: "agent",
  tags: ("stateless",),
  links: (),
  status: done(2026, 12, 18),
)

== AS-IS

Ten names can bury the one reason for a change. Omitting the list hides new goals.

== TO-BE

Let `#Neutral(10)` rate exactly ten remaining goals. Refuse a wrong count, duplicate verdict or missing benefit. Keep explicit verdicts.

== Goals

+ #Helps(
    adopter,
    to: read-tasks-at-a-glance,
  )[because the reason stands out beside a short count.]
+ #Neutral(10).

== Out of scope

Keep explicit goal verdicts and the public prelude unchanged.
