#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: slot(
    "title",
    prompt: "What work needs doing?",
    example: "Test the empty listing",
  ),
  x-kind: slot(
    "kind",
    choices: ("feat", "fix", "refactor", "docs", "test", "dev", "milestone"),
    example: "test",
  ),
  x-assignee: "agent",
  tags: slot("tags", kind: "list", default: ()),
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
