#import "@local/mindtape:0.4.0": *

#show: task.with(
  title: "Expire idle sessions",
  status: wip(2026, 9, 28),
  x-priority: (impact: 8, confidence: 1, ease: 5),
  x-due: datetime(year: 2026, month: 10, day: 15),
  x-assignee: "ada",
  tags: ("backend", "security"),
  links: edge("depends-on", "pick-a-session-store.typ"),
)

== AS-IS

A session stays valid until logout, however long it sits idle.
