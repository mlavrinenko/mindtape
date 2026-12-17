#import "@local/mindtape:0.4.0": *
#show: task.with(
  title: "Write onboarding docs",
  status: todo(2026, 6, 22),
  x-priority: (impact: 3, confidence: 1, ease: 5),
  links: edge("depends-on", "add-dark-mode.typ"),
  tags: ("docs",),
)

= Summary

Document the new settings screen, including the dark mode toggle.
