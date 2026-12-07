#import "@local/mindtape:0.4.0": *

#show: task.with(
  title: "Keep the legacy CLI working",
  status: cancelled(2026, 8, 22)[the rewrite lands instead],
  x-priority: (impact: 3, confidence: 1, ease: 5),
  tags: ("cli",),
)

= Summary

Freeze the old CLI where it is: bug fixes only, no new flags.
