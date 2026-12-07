#import "@local/mindtape:0.4.0": *

#show: task.with(
  title: "Rotate the signing key",
  status: proposed(2026, 9, 25),
  recur: every(months: 3),
  x-priority: (impact: 4, confidence: 1, ease: 8),
  tags: ("security",),
  x-ops: (runbook: "docs/runbooks/rotate-key.md"),
)
