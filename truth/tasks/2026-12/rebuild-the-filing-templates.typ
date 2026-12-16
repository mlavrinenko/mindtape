#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Rebuild the filing templates",
  x-kind: "dev",
  x-priority: (
    impact: 10,
    confidence: 0.8,
    ease: 5,
  ),
  x-difficulty: 6,
  tags: ("mt", "stateless"),
  x-assignee: "agent",
  status: proposed(2026, 12, 17),
  links: parent("separate-product-intent-from-implementation-plans.typ"),
)

== AS-IS

Filing a change requires a plan even when the owner has yet to choose the behavior.

+ Run `mt templates` and `mt add -t decision --describe`.
+ 🔴 Fifteen forms split work by kind, risk and source. The prompt under Changes tells the author to list the decision itself.

== TO-BE

- 🟢 Start from the approved examples of filed tasks. Replace the templates as a set. Require a section at the first state that needs it. Never ask for a file plan, estimate or review label on an outcome.
- 🟢 Keep the link to an approved example separate from task nesting. An agent can split work across months. Check the target on writes and with `mt check`. A fix needs a repro and an expected result.
- 🟢 Keep edits to golden files separate from edits to the code. Require fresh approval for a different example. Check the actual result against the approved example before closing the change.

```text
Approve an example before planning      allow
Start a feature under a draft           refuse
Start a fix for a regression alone      allow
Change an approved default in place     refuse
Split a plan into two tasks             allow
Finish with only cancelled work         refuse
Finish with a different result          refuse
Finish with work done and a match       allow
```

== Changes

- `.mindtape/templates/`: replace all fifteen forms. Choose a form by what the author knows at filing, not by commit type.
- `.mindtape/config.toml`: replace the rules that require a plan on every open task. Check the budget on the work and guard the approved examples at commit.
- `contrib/ask-refactoring/`: adapt the four sweeps to the same forms.
- `.config/vale.ini`: reject review labels in task prose. Test a literal example in code as a control.
- `.just/scripts/check-examples.sh`: test the cases in a temporary backlog. Check that a refusal leaves the file alone.
- `docs/src/contributing.typ`: update the filing instructions and regenerate the guide.

== Out of scope

- Changes to the packs other projects use. If a local rule cannot resolve the target, isolate the missing operation rather than comparing file names.

== Dogfood

Restoring the speed of `mt ls` takes one fix. Changing the rows it lists by default needs an approved example.

== Goals

+ #Helps(adopter, to: read-tasks-at-a-glance)[because the owner can read the outcome without a file plan].
+ #Helps(adopter, to: run-checks-at-the-write)[because a draft example cannot authorize work].
+ #Neutral(guide-the-implementer, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
