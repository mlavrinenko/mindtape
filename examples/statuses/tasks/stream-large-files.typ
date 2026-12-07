#import "@local/mindtape:0.4.0": *

#show: task.with(
  title: "Stream large files",
  // docs:slice custom-status
  status: status("on-hold", 2026, 7, 2, note: [waiting on the storage quota]),
  // docs:end
  x-priority: (impact: 5, confidence: 1, ease: 5),
)

= Summary

Import a file larger than memory without loading it whole.
