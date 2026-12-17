#import "@local/mindtape:0.4.0": *

#show: task.with(
  title: "Fix the login redirect",
  status: todo(2026, 7, 1),
  // docs:slice links-invalid
  links: edge("depends-on", "add-a-session-store.typ"),
    edge("related", "log-failed-logins.typ")[same handler],
  // docs:end
)
