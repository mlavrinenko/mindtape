#import "@local/mindtape:0.4.0": *

#show: task.with(
  title: "Retry failed invoice payments",
  status: todo(2026, 9, 25),
  x-kind: "feat",
  x-priority: (impact: 6, confidence: 1, ease: 5),
  tags: ("billing",),
  x-team: "payments",
  links: edge("depends-on", "rotate-the-signing-keys.typ"),
)

= Summary

The payment webhook signs its callbacks with the key the rotation replaces.
