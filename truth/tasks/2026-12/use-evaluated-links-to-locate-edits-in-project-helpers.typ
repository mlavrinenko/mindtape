#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  x-kind: "refactor",
  title: "Use evaluated links to locate edits in project helpers",
  x-assignee: "agent",
  tags: ("stateless",),
  links: (),
  status: proposed(2026, 12, 18),
)

== AS-IS

The source scanner recognizes six names even though a project can define its own helper. A move can miss a target.

== TO-BE

Use evaluated links to check literal edits inside the links argument. Leave unrelated calls alone. Refuse an ambiguous rewrite rather than guess. Test custom helpers and computed paths.

== Out of scope

Do not change how a project authors a link or how rules read one.
