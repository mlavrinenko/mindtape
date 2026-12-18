#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  x-kind: "dx-change",
  title: "Run command examples and promote approved files together",
  x-assignee: "agent",
  tags: ("stateless",),
  links: (),
  status: proposed(2026, 12, 18),
)

== AS-IS

A combined transcript needs its own parser and covers only two commands. The commit hook refuses a closing task alongside its implementation.

== TO-BE

Separate arguments from expected output. Test prompts, failures and writes on copies. Verify all approved paths together, including deletions, while allowing other examples and code in the commit.

== Goals

+ #Helps(
    maintainer,
    to: keep-changes-safe,
  )[because the approved files and code land together.]
+ #Neutral(10).

== Out of scope

Keep full-screen interfaces and shell scripts out of the case runner.
