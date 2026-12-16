#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Restore fast listings and task checks",
  x-kind: "fix",
  x-priority: (
    impact: 10,
    confidence: 1.0,
    ease: 5,
  ),
  x-difficulty: 6,
  tags: ("mt", "stateless"),
  x-assignee: "agent",
  status: proposed(2026, 12, 17),
)

== AS-IS

A warm listing takes seven seconds to show one open task.

+ Run `mt ls` twice in this repo. The cache holds 1,284 tasks.
+ 🔴 The second listing still takes nearly seven seconds.

```
$ time mt ls > /dev/null
real  0m6.909s
```

+ Flip a task. The hook runs `mt check` on the same backlog. The flip printed its result but the command had not returned after three minutes.

== Environment

- Linux, `mt 0.6.0` from `just build-mt` at `4e8ac2879`.

== TO-BE

- 🟢 A warm listing takes less than a second on this machine. A check runs the same rules without paying for unused bindings on every task.
- 🟢 Compare the rows and diagnostics before and after the change. Time both commands with the same build and backlog.

```
$ time mt ls > /dev/null
$ time mt check -q
```

== Changes

- `crates/mindtape/src/expr/mod.rs`: expose the record builder to the filter module.
- `crates/mindtape/src/expr/value.rs`: build only the fields a query reads unless it reads the whole task.
- `crates/mindtape/src/filter/record_config_tests.rs`: cover the work a simple query avoids and the bindings a view needs.
- `crates/mindtape/src/filter/prelude.rs`: keep unused helpers out of the query.
- `crates/mindtape/src/filter/record.rs`: reuse preparation across rows.
- `crates/mindtape/src/filter/record_native.rs`: include the names a nested view reads.

== Out of scope

- A second evaluator or a change to the query language. A project still writes Typst.

== Dogfood

Time the default view and the check the flip hook runs on this backlog.

== Goals

+ #Helps(adopter, to: run-checks-at-the-write)[because a developer can wait for the same checks instead of skipping them to get back to work].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
