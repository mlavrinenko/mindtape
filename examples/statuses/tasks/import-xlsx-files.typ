#import "@local/mindtape:0.4.0": *

#show: task.with(
  title: "Import XLSX files",
  status: proposed(2026, 7, 2),
  x-priority: (impact: 5, confidence: 1, ease: 5),
  links: edge("depends-on", "add-a-dry-run-flag.typ"),
)

= Summary

Accept a spreadsheet wherever a CSV file is accepted.
