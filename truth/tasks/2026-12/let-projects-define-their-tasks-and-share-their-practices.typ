#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Let projects define their tasks and share their practices",
  x-kind: "decision",
  x-priority: (
    impact: 5,
    confidence: 0.8,
    ease: 5,
  ),
  x-difficulty: 3,
  tags: ("mt", "stateless"),
  x-assignee: "max",
  status: proposed(2026, 12, 16),
)

== AS-IS

Our goals would let our own packs use tools that other projects lack.

+ Take a pack that adds due dates. Check whether a project can adopt it and change when a date turns red.
+ 🔴 Both tests would pass even if the binary knew how to color only that one field. Try the same rule on a date the project defines.

== TO-BE

- 🟢 Each team decides what a task looks like and how work happens. It can query its tasks, enforce its rules and share its practices.
- 🟢 Rust reads files, checks types and references, and runs rules quickly. A project defines what the values mean in Typst. It can publish a pack that another project adopts in one line and changes locally.
- 🟢 When we file a practice, show how a project can build it with the same public tools we use. Config alone counts. If the project cannot do it, say what the engine lacks.

== Changes

- `truth/tasks/2026-12/check-pack-authorship-when-filing-a-practice.typ`

== Alternatives

- Give our own packs private rules. Then only we can change the practice.
- Model every kind of object. A project can need a different task without needing a database.

== Out of scope

- A common task format for every project. Two projects may disagree about which fields a task needs.

== Dogfood

One project uses `mindtape:dates`. Another writes its own due date field, overdue rule and column. Both see the same overdue tasks. The second can change the rule without a new binary.

== Goals

+ #Helps(adopter, to: keep-the-engine-agnostic)[because a project can choose its own task shape].
+ #Helps(adopter, to: adopt-in-one-line)[because one project can share a practice and another can change it].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
