#import "@local/mindtape:0.4.0": *

// One slot per ICE leaf feeds both `priority` and `x-priority`, so the two
// agree. `x-priority` is the record the `priority` collector scores.
#let impact = slot("impact", kind: "int", default: 5)
#let confidence = slot("confidence", kind: "float", default: 0.8)
#let ease = slot("ease", kind: "int", default: 5)

#show: task.with(
  title: slot(
    "title",
    prompt: "Task title",
    example: "Retry failed invoice payments",
  ),
  priority: ice(impact: impact, confidence: confidence, ease: ease),
  x-priority: (impact: impact, confidence: confidence, ease: ease),
  tags: slot("tags", kind: "list", default: ()),
)

== Summary

#slot(
  "summary",
  kind: "text",
  prompt: "The problem, stated once",
  default: "- TODO: what is wrong today, and why it matters",
)

== Acceptance criteria

#slot(
  "acceptance",
  kind: "text",
  default: "- TODO: a condition someone else can check without asking you",
)

== Non-goals

#slot(
  "non-goals",
  kind: "text",
  default: "- TODO: what this task deliberately will not touch",
)

== Files

#slot(
  "files",
  kind: "text",
  default: "- TODO: paths this task expects to change",
)
