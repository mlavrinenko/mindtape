#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  x-kind: "ux-change",
  title: slot(
    "title",
    prompt: "What should users be able to do?",
    example: "Show the status beside each title",
  ),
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
  prompt: "Show each resulting file in a block. Label it with its path under examples/.",
  example: ````typ
  ```json
  ["ls", "--columns", "title,status"]
  ```
  #label("examples/own-kind/cases/report/args.json")

  ```text
  TITLE              STATUS
  Export the report  todo

  1 of 1 task · default view (not terminal and (start == none or start <= date(now())))
  ```
  #label("examples/own-kind/cases/report/stdout.txt")
  ````,
)

== Goals

// docs:slice goals-slot
#slot(
  "goals",
  kind: "raw",
  required: true,
  prompt: "Explain each benefit or cost. Count the remaining goals with Neutral(n).",
  example: ```typ
  + #Helps(adopter, to: explain-itself)[because the listing shows which tasks have started].
  + #Neutral(10).
  ```,
)
// docs:end
