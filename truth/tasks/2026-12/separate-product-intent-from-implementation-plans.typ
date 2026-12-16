#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Separate product intent from implementation plans",
  x-kind: "decision",
  x-priority: (
    impact: 10,
    confidence: 1,
    ease: 5,
  ),
  x-difficulty: 3,
  tags: ("mt", "stateless"),
  x-assignee: "max",
  status: proposed(2026, 12, 16),
)

== AS-IS

I have to plan the work before I can say what users need.

+ Run `mt templates`. Pick one of fifteen forms to change which tasks `mt ls` shows by default.
+ 🔴 `mt add -t feat --describe` asks for a file plan. When the plan changes, I have to read it again to catch a change to the default.

== TO-BE

- 🟢 Replace all fifteen templates with a few short forms. Ask only what I know at filing. Ask for the rest when the work needs it.
- 🟢 For a feature or a change to what users see or do, I name the problem and show the result I want in a golden file. I review the example, not a plan.
- 🟢 Once I approve the example, an agent files one or more tasks to match it. The agent can split the work or change the plan. A change to the example needs my approval again.
- 🟢 Keep the change open until the work delivers the example. File just one fix to restore agreed behavior.

== Changes

- `truth/tasks/2026-12/rebuild-the-filing-templates.typ`

== Alternatives

- Put the plan below the outcome. I still have to read each edit to see which part changed.
- Ask me to approve each piece of work. Three tasks would mean three reviews of the same outcome.

== Out of scope

- A new review for internal changes that leave the user experience alone. Other projects choose their own review process.

== Dogfood

A project has two open tasks. One starts today and one tomorrow. I approve which titles `mt ls` prints by default. A faster listing must still print those titles.

== Goals

+ #Helps(adopter, to: read-tasks-at-a-glance)[because the reader sees the outcome before any plan].
+ #Helps(adopter, to: guide-the-implementer)[because an example tells the implementer how to check the result without prescribing a solution].
+ #Neutral(run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
