#import "@local/mindtape:0.4.0": *

#show: task.with(
  title: "Document the auth flow",
  status: todo(2026, 8, 6),
  x-priority: (impact: 4, confidence: 1, ease: 5),
  tags: ("docs",),
)

= Summary

A sequence diagram of the token exchange plus the failure modes.
