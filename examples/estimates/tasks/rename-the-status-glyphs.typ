#import "@local/mindtape:0.4.0": *

#show: task.with(
  title: "Rename the status glyphs",
  status: todo(2026, 9, 2),
  x-priority: (impact: 3, confidence: 1, ease: 5),
  x-difficulty: 1,
  // Mechanical, so the judgment rule's `when` does not match and the
  // mechanical cap of 15 is the one that binds.
  estimate: (files: 12),
)

= Summary

One decision spread over every legend entry and the fixtures that quote them.
