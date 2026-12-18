#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Separate product intent from implementation plans",
  x-kind: "dx-change",
  tags: ("mt", "stateless"),
  x-assignee: "max",
  status: done(
    2026,
    12,
    19,
  )[Three project forms separate example review from delivery. The example gate checks linked work and tests approval, drift and promotion.],
)

== AS-IS

I have to plan the work before I can say what users need.

+ Run `mt templates`. Pick one of fifteen forms to change which tasks `mt ls` shows by default.
+ `mt add -t feat --describe` asks for a file plan. When the plan changes, I have to read it again to catch a change to the default.

== TO-BE

- Replace all fifteen templates with a few short forms. Ask only what I know at filing. Ask for the rest when the work needs it.
- For a feature or a change to what users see or do, I name the problem and show the result I want in a golden file. I review the example, not a plan.
- Once I approve the example, an agent files one or more tasks to match it. The agent can split the work or change the plan. A change to the example needs my approval again.
- Keep the change open until the work delivers the example. File just one fix to restore agreed behavior.

== Out of scope

Keep project policy out of the binary, shared Typst library and packs. The fallback template has its own task, `zeg`.

== Goals

+ #Helps(adopter, to: read-tasks-at-a-glance)[because the reader sees the outcome before any plan].
+ #Helps(adopter, to: guide-the-implementer)[because an example tells the implementer how to check the result without prescribing a solution].
+ #Neutral(run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
