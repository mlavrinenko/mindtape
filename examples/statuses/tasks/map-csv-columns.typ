#import "@local/mindtape:0.4.0": *

#show: task.with(
  title: "Map CSV columns to task fields",
  status: cancelled(2026, 6, 29)[the importer reads the header row as-is],
  x-priority: (impact: 4, confidence: 1, ease: 5),
  links: edge("parent", "ship-the-csv-importer.typ"),
)

= Summary

Let the user pick which column becomes the title.
