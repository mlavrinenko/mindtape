#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  x-kind: slot(
    "kind",
    choices: ("feat", "fix", "refactor", "docs", "test", "dev", "milestone"),
    example: "test",
  ),
  title: slot(
    "title",
    prompt: "What work needs doing?",
    example: "Test the empty listing",
  ),
  x-assignee: "agent",
  tags: slot(
    "tags",
    kind: "list",
    default: (),
    prompt: "No persistent state? Add `stateless`. Otherwise, under Rollback, number how to restore the previous state and how to verify it before `mt wip`.",
    example: ("mt", "stateless"),
  ),
  links: slot(
    "links",
    kind: "links",
    default: (),
    prompt: "Use implements for an approved UX change and parent for a split.",
  ),
)

== AS-IS

#slot(
  "as-is",
  kind: "raw",
  prompt: "Where to start. For a fix, give the steps and actual result.",
  example: "Run `mt ls` in an empty project. No test covers the result.",
)

== TO-BE

#slot(
  "to-be",
  kind: "raw",
  prompt: "What result would prove the work is done?",
  example: "A test checks the exit code and the empty table.",
)
