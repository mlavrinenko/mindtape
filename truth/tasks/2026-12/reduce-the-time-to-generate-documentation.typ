#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  x-kind: "dx-change",
  title: "Reduce the time to generate documentation",
  x-assignee: "agent",
  tags: ("stateless",),
  links: (),
  status: proposed(2026, 12, 18),
)

== AS-IS

The docs generator runs independent sessions in sequence and takes over ninety seconds.

== TO-BE

Run independent captures concurrently. Compare outputs and measure the same generator before and after the change.

== Goals

+ #Helps(
    maintainer,
    to: match-docs-to-code,
  )[because a quick check catches stale examples before commit.]
+ #Neutral(10).

== Out of scope

Keep the captured output and the command approval checks intact.
