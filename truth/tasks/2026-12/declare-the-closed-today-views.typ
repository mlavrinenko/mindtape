#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Declare the closed-today views",
  x-kind: "dev",
  priority: ice(
    impact: 3,
    confidence: 0.95,
    ease: 9,
  ),
  difficulty: 1,
  tags: ("mt", "dogfood", "stateless"),
  assignee: "agent",
  status: done(2026, 12, 3),
)

== AS-IS

`mt ls @closed-today` refuses because the repo doesn't declare that view.

+ 🔴 `mt ls @closed-today` prints `error: unknown view: 'closed-today'`.
+ 🔴 `sp4` landed the `modified` field, but the request's example view is not in `.mindtape/config.toml`.

== TO-BE

- 🟢 `mt ls @closed-today` lists the terminal tasks whose file changed today.
- 🟢 `mt ls @closed-yesterday` lists the terminal tasks whose file changed yesterday.

== Changes

- `.mindtape/config.toml`: the `closed-today` and `closed-yesterday` views.

== Dogfood

The request that filed `sp4` asked for `mt ls @closed-today`. The field is half the answer, and the view is the other half. The views are mechanical fan-out, so they close in their own task rather than widening `sp4` past its five-file cap.

== Goals

+ #Helps(adopter, to: keep-plain-files)[the view reads the file's own mtime, with no index or database].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
