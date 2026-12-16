#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Let a project omit the fallback task template",
  x-kind: "dev",
  x-assignee: "agent",
  tags: ("found", "stateless"),
  links: (
    (task: "rebuild-the-filing-templates.typ", kind: "surfaced-by", note: none),
  ),
  status: proposed(2026, 12, 17),
)

== AS-IS

Run `mt templates` with three project templates and a default other than `task`.
The list includes a fourth form. `mt check` warns about a built-in form that cannot meet our rules.


== TO-BE

Let projects expose only their own forms. Verify that discovery, filing and template checks agree.
Keep a working fallback in an empty project. Start in `crates/mindtape/src/config/templates.rs`.

