#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  x-kind: "refactor",
  title: "Read doc keys with Typst eval",
  x-assignee: "agent",
  tags: ("tooling", "stateless"),
  links: () + edge("parent", "align-the-typst-cli-with-the-compiler-in-mt.typ"),
  status: proposed(2026, 12, 19),
)

== AS-IS

`.just/scripts/check-doc-coverage.sh` and `.just/scripts/check-doc-facts.sh` write temporary Typst files to export dictionary keys as metadata. The CLI warns on every query.

== TO-BE

Use `typst eval` with a direct import and return the keys. Compare the sorted sets with the drivers before deleting them. Keep the generated input lock. A misspelled import must fail the gate. Run `just docs coverage` and `just docs facts`.
