#import "@local/mindtape:0.4.0": *

#show: task.with(
  title: "Groom the backlog",
  status: todo(2026, 9, 14),
  x-priority: (impact: 4, confidence: 1, ease: 5),
  tags: ("process",),
  // docs:slice every-weeks
  recur: every(weeks: 1, on: (mon,)),
  // docs:end
)

= Summary

Close what went stale, re-rank the top of the list, and pick the week's bet.
