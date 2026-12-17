#import "@local/mindtape:0.4.0": *

#show: task.with(
  title: "Add a dry-run flag to the importer",
  status: wip(2026, 7, 1),
  x-priority: (impact: 6, confidence: 1, ease: 5),
  links: edge("depends-on", "parse-csv-rows.typ"),
)

= Summary

Print the tasks an import would write, and write nothing.
