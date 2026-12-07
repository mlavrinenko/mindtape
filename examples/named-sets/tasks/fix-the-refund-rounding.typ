#import "@local/mindtape:0.4.0": *

#show: task.with(
  title: "Fix the refund rounding",
  status: todo(2026, 9, 29),
  x-kind: "fix",
  x-priority: (impact: 5, confidence: 1, ease: 5),
  tags: ("billing",),
  x-team: "payments",
)

= Summary

A refund of 10.005 rounds down, so the customer gets a cent less.
