#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  x-kind: "dev",
  title: "Honor date offsets in the Typst World",
  x-assignee: "agent",
  tags: ("substrate", "stateless"),
  links: () + edge("parent", "align-the-typst-cli-with-the-compiler-in-mt.typ"),
  status: done(2026, 12, 19),
)

== AS-IS

In `typst-world` 0.5.8, `World.today` ignores the offset and reads the local clock on every call. Two reads in one evaluation can straddle midnight.

== TO-BE

Use `typst-kit` `Time` in `typst-world`. With a fixed Unix epoch, a negative thirty minute offset must return 1969-12-31 and UTC must return 1970-01-01. Share one clock per evaluation. Check cache behavior across dates before updating the dependency in the workspace.

=== Results

`typst-world` 0.5.9 passed the epoch and offset tests. `typst-harvest` 0.7.0 reports clock reads per file. Two runs against one cache with different dates refreshed an imported date and picked up a task that had not emitted a marker the day before.

== Out of scope

Keep the date override syntax and the task record format unchanged.
