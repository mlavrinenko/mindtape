#import "@local/mindtape:0.4.0": *

#show: task.with(
  title: "Search is too slow on large backlogs",
  status: todo(2026, 9, 4),
  x-priority: (impact: 7, confidence: 1, ease: 5),
  tags: ("perf",),
)

= Summary

P95 query time crosses 800 ms once a project passes fifty thousand rows.
