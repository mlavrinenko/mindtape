#import "@local/mindtape:0.4.0": *

#show: task.with(
  title: "Wire OAuth into the API",
  status: wip(2026, 8, 12)[behind a feature flag],
  x-priority: (impact: 8, confidence: 1, ease: 5),
  tags: ("auth", "backend"),
  // docs:slice depends-on-related
  links: edge("depends-on", "pick-a-provider.typ")
    + edge("parent", "auth-epic.typ")
    + edge("related", "write-docs.typ")[the docs ship in the same release],
  // docs:end
)

= Summary

Exchange the provider's code for a token, then map it to a local session.
