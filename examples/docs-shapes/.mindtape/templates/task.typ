#import "@local/mindtape:0.4.0": *

#show: task.with(
  title: slot("title", example: "Throttle failed logins per IP"),
  x-difficulty: slot("x-difficulty", kind: "int", default: 2),
  x-kind: slot("kind", example: "feat"),
  x-score: (impact: 6, confidence: 0.9, ease: 6),
)

== AS-IS

#slot(
  "as-is",
  kind: "raw",
  example: ```typ
  Every login attempt reaches the password check, with no slowdown.
  ```,
)

== TO-BE

#slot(
  "to-be",
  kind: "raw",
  example: ```typ
  - 🟢 After 5 failed logins in a minute, an IP gets `429 Too Many Requests`.
  ```,
)

== Changes

#slot(
  "changes",
  kind: "raw",
  example: ```typ
  - `src/auth/login.rs`: count failures per IP and refuse past the limit.
  - `src/state.rs`: keep the failure counters in `AppState`.
  ```,
)

== Out of scope

#slot(
  "out-of-scope",
  kind: "raw",
  example: ```typ
  - Locking the account itself. This task slows down one IP.
  ```,
)
