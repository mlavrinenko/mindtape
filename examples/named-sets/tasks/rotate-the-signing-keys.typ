#import "@local/mindtape:0.4.0": *

#show: task.with(
  title: "Rotate the JWT signing keys",
  status: wip(2026, 9, 28),
  x-kind: "chore",
  x-priority: (impact: 7, confidence: 1, ease: 5),
  tags: ("auth", "security"),
  x-team: "platform",
)

= Summary

The signing key has not changed since launch.
