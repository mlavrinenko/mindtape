#import "@local/mindtape:0.4.0": *

#show: task.with(
  title: slot("title", example: "Fix the 404 page typo"),
  x-difficulty: slot("x-difficulty", kind: "int", default: 1),
  x-kind: "fix",
  x-score: (impact: 2, confidence: 0.8, ease: 4),
)

== AS-IS

#slot(
  "as-is",
  kind: "raw",
  example: ```typ
  The 404 page says "Page not founds".
  ```,
)

== TO-BE

#slot(
  "to-be",
  kind: "raw",
  example: ```typ
  - 🟢 The 404 page says "Page not found".
  ```,
)

== Changes

#slot(
  "changes",
  kind: "raw",
  example: ```typ
  - `src/web/not-found.rs`: drop the plural.
  ```,
)

== Out of scope

#slot(
  "out-of-scope",
  kind: "raw",
  example: ```typ
  - The rest of the copy.
  ```,
)
