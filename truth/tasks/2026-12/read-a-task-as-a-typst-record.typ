#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Read a task as a Typst record",
  x-kind: "feat",
  x-priority: (
    impact: 5,
    confidence: 0.95,
    ease: 7,
  ),
  x-difficulty: 2,
  tags: ("mt", "stateless"),
  x-assignee: "agent",
  status: done(2026, 12, 13),
)

== AS-IS

A filter reaches a task only through the `evalexpr` walk, which answers each name with its own value model.

+ Run `mt ls 'modified == status.date'`. Both sides read as text, so a timestamp and a date never compare equal.
+ Run `mt ls 'has(estimate)'`. Presence is a function because a value has no `none` to compare against.
+ 🔴 A query reaches one task at a time. A set-wide question needs `count(...)`, a Rust function that walks the set again.

== TO-BE

- 🟢 Every core field reaches a query as a Typst value. Text arrives as `str`, a number as `int` or `float`, a date or date-time as `datetime`, a list as `array`, a dictionary as `dict`, and an absent optional as `none`.
- 🟢 `links` is an array of dictionaries, each carrying `task` as written, `kind`, and `note` when the kind takes one.
- 🟢 `tasks` is the whole loaded set as the same records, so a set-wide question is an array method over it.
- 🟢 `task` is the record itself, so `task.status` and the bare `status` read one value.

```typst
status != none and priority >= 7
tasks.filter(t => t.status == "wip").len() <= 3
links.any(l => l.kind == "depends-on" and l.task == "publish")
modified > datetime.today() - duration(days: 30)
```

== Changes

- `crates/mindtape/src/expr/value_tests.rs`: the red test first, a task with a date, a dictionary, a list and an edge, read back as the values above.
- `crates/mindtape/src/expr/value.rs`: `task_value(&Task, &Config) -> Value` and `tasks_value(&[Task], &Config) -> Value`, plus the date and dictionary branches.
- `crates/mindtape/src/expr/mod.rs`: export the two builders.
- `crates/mindtape/src/expr/bindings.rs`: the `let` lines a wrapper needs, one per core field and per declared `x-` field, each reading the record.

== Alternatives

- Keep a mindtape value tree beside Typst's, as `evalexpr`'s `Value` is: two models to keep in step, and a date that loses its type crossing between them.
- Serialize a task to JSON and read it back in Typst: a date becomes text, which is the defect this task ends.
- Read each field through a function call (`task.at("status")`): the name stops being checkable at compile time.

== Out of scope

- Only tests read the record. The filter swap comes next and brings `terminal`, `ready` and `blocked` with it.
- `--json` and CSV keep their own shaping. This record is the query's view only.

== Dogfood

Every filter in this repo's config and backlog reads `status`, `x-kind`, `x-due` and `links` from this record. One builder fixes the value each name carries.

== Goals

+ #Helps(adopter, to: beat-markdown)[because a field reaches a query as a value, not as text parsed back into one].
+ #Helps(adopter, to: keep-the-engine-agnostic)[because the record is Typst's own, so a project's query and a project's rule read the same shapes].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, adopt-in-one-line, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
