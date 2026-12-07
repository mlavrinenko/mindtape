#import "@local/mindtape:0.4.0": *

#show: task.with(
  title: "Audit dependencies nightly",
  status: todo(2026, 9, 14),
  x-priority: (impact: 6, confidence: 1, ease: 5),
  tags: ("deps",),
  // docs:slice every-days
  recur: every(days: 1),
  // docs:end
)

= Summary

Run the advisory audit after the nightly build and file anything exploitable.
