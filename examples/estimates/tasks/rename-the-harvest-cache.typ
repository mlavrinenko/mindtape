#import "@local/mindtape:0.4.0": *

#show: task.with(
  title: "Rename the harvest cache",
  status: todo(2026, 9, 1),
  x-priority: (impact: 4, confidence: 1, ease: 5),
  x-difficulty: 3,
  // docs:slice count
  // Two new files, plus every file that names the type today.
  estimate: (files: count(2, grep(`HarvestCache`))),
  // docs:end
)

= Summary

Rename `HarvestCache` to `TaskCache`, and split its disk format into two new
files.
