#import "@local/mindtape:0.4.0": *

#show: task.with(
  title: "Add a session store",
  status: done(2026, 6, 10),
  x-priority: (impact: 6, confidence: 1, ease: 5),
)

= Summary

Keep each login session in a store the API can read back.
