#import "@local/mindtape:0.4.0": *
#show: task.with(
  title: "Fix the cart total rounding",
  status: wip(2026, 9, 28),
  x-priority: (impact: 8, confidence: 1, ease: 5),
)

= Summary

A cart of three items at 0.10 totals 0.30000000000000004.
