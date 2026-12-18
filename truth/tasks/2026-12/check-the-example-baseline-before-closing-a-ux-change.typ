#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  x-kind: "dx-change",
  title: "Check the example baseline before closing a UX change",
  x-assignee: "agent",
  tags: ("stateless",),
  links: (),
  status: proposed(2026, 12, 19),
)

== AS-IS

The verifier compares the approved result with the index but misses changes to the files the owner reviewed. A file can even be absent from Git at review.

== TO-BE

Bind approval to the actual contents or absence of every labelled path. Refuse a stale approval before applying the patch, closing the task or committing the outcome. Let the owner review a new baseline. Exercise changed, new and deleted paths in a temporary repository.

== Out of scope

Keep AS-IS as prose. Do not copy examples into it or require authors to calculate hashes.

== Goals

+ #Helps(maintainer, to: keep-changes-safe)[because an old approval cannot overwrite a newer example].
+ #Neutral(10).
