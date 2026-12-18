#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Let projects define their tasks and share their practices",
  x-kind: "dx-change",
  tags: ("mt", "stateless"),
  x-assignee: "agent",
  status: accepted(2026, 12, 19),
)

== AS-IS

Our goals would let our own packs use tools that other projects lack.

+ Take a pack that adds due dates. Check whether a project can adopt it and change when a date turns red.
+ Both tests would pass even if the binary knew how to color only that one field. Try the same rule on a date the project defines.

== TO-BE

- Each team decides what a task looks like and how work happens. It can query its tasks, enforce its rules and share its practices.
- Rust reads files, checks types and references, and runs rules quickly. A project defines what the values mean in Typst. It can publish a pack that another project adopts in one line and changes locally.
- When we file a practice, show how a project can build it with the same public tools we use. Config alone counts. If the project cannot do it, say what the engine lacks.

Close this change when `kr7` passes its three filing cases and `just check-examples` passes the date comparison. The rule must refuse a built-in pack alone, accept a project example and record a missing capability as a gap.

== Out of scope

This change covers how we file and check practices in this repository. A new capability in the binary, shared library or packs needs its own task.

== Goals

+ #Helps(adopter, to: keep-the-engine-agnostic)[because a project can choose its own task shape].
+ #Helps(adopter, to: adopt-in-one-line)[because one project can share a practice and another can change it].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
