#import "@local/mindtape:0.4.0": *

#show: task.with(
  title: "Ship the CSV importer",
  status: done(2026, 7, 3),
  x-priority: (impact: 8, confidence: 1, ease: 5),
)

= Summary

Users upload a CSV file and get one task per row.
