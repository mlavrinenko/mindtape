#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  x-kind: "refactor",
  title: "Move named link helpers into the project prelude",
  x-assignee: "agent",
  tags: ("stateless",),
  links: ()
    + related(
      "let-projects-choose-every-link-kind.typ",
    )[The Typst side of the same migration.],
  status: done(2026, 12, 18),
)

== AS-IS

The shared Typst package exports six project decisions. A project that uses only its own links still imports them.

== TO-BE

Leave `edge` in the package. Keep the six shortcuts in our project prelude. Check that the current package works without the shortcuts and that our tasks still load.

== Out of scope

Keep the archived packages and the Rust link rules intact.
