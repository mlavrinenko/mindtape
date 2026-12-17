#import "@local/mindtape:0.4.0": *

#show: task.with(
  title: "Speed up backlog search",
  status: cancelled(2026, 9, 5)[same problem as search-too-slow],
  x-priority: (impact: 7, confidence: 1, ease: 5),
  tags: ("perf",),
  // docs:slice duplicates
  links: edge("duplicates", "search-too-slow.typ"),
  // docs:end
)

= Summary

Filed from a support thread before anyone checked the backlog.
