#import "@local/mindtape:0.4.0": *

#show: task.with(
  title: "Parse CSV rows",
  status: done(2026, 6, 28),
  x-priority: (impact: 7, confidence: 1, ease: 5),
  links: edge("parent", "ship-the-csv-importer.typ"),
)

= Summary

Read quoted fields and embedded newlines the way RFC 4180 describes them.
