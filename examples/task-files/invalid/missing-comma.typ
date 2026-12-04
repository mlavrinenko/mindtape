#import "@local/mindtape:0.4.0": *

#show: task.with(
  // docs:slice comma-invalid
  title: "Fix the login redirect"
  x-assignee: "ada",
  // docs:end
  status: todo(2026, 7, 1),
)
