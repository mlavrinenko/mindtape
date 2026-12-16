#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: slot(
    "title",
    prompt: "What should users be able to do?",
    example: "Show the status beside each title",
  ),
  x-kind: "ux-change",
  x-assignee: "max",
)

== AS-IS

#slot(
  "as-is",
  kind: "raw",
  prompt: "Who runs into what problem?",
  example: "I cannot tell whether the report has started from the title alone.",
)

== TO-BE

#slot(
  "to-be",
  kind: "raw",
  prompt: "Show the result. Before approval, use a fenced diff against truth/golden/.",
  example: ````typ
  ```diff
  --- a/truth/golden/report.txt
  +++ b/truth/golden/report.txt
  @@ -1,5 +1,5 @@
  -$ mt -w examples/own-kind ls --columns title
  -TITLE
  -Export the report
  +$ mt -w examples/own-kind ls --columns title,status
  +TITLE              STATUS
  +Export the report  todo

   1 of 1 task · default view (not terminal and (start == none or start <= date(now())))
  ```
  ````,
)

== Goals

// docs:slice goals-slot
#slot(
  "goals",
  kind: "raw",
  required: true,
  prompt: "Explain each benefit or cost. Group the other goals under Neutral.",
  example: ```typ
  + #Helps(adopter, to: explain-itself)[because the listing shows which tasks have started].
  + #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
  ```,
)
// docs:end
