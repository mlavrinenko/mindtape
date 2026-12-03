#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Add a `date()` value function to filters",
  x-kind: "feat",
  priority: ice(
    impact: 4,
    confidence: 0.95,
    ease: 9,
  ),
  difficulty: 2,
  tags: ("mt", "cli", "stateless"),
  assignee: "agent",
  status: proposed(2026, 12, 3),
)

== AS-IS

A timestamp and a date never compare equal, so `modified == status.date` doesn't match anything.

+ Run `mt ls 'modified == status.date'` in a project.
+ 🔴 It lists nothing, because `modified` is `YYYY-MM-DDTHH:MM:SS` and `status.date` is `YYYY-MM-DD`.
+ `mt ls 'modified >= status.date && modified < ...'` needs a second date to close the window, and the filter language has no date arithmetic on a field.

== TO-BE

- 🟢 `date(modified)` is the timestamp's date part, `YYYY-MM-DD`.
- 🟢 `date("2026-12-03T14:32:07")` is `2026-12-03`. A literal works too.
- 🟢 `date(modified) == status.date` is "the file changed on the day the task was closed".
- 🟢 A value that is not a date or timestamp is a filter error naming `date()`.

```
$ mt ls 'date(modified) == status.date'
SLUG#  STATUS  TITLE                 FILE
a1b    done    Close the parser gap  truth/tasks/2026-12/close-the-parser-gap.typ
```

== Changes

- `crates/mindtape/src/filter/compare.rs`: the `date` arm in `operand()`, reading a field or literal and truncating a timestamp to its date part.
- `www/content/filters.typ`: the `date()` row in the functions table.
- `skills/mindtape/references/filters.md`: the `date()` sentence.

== Alternatives

- `modified|date`: the pipe spelling. It needs a pre-lex rewrite of the filter string, because `evalexpr` has no `|` operator, and the rewrite has to guess where the left operand ends. A function call is the grammar the language already has.
- `modified.date`: a second field for the same value. The field registry would carry two names for one mtime, and `date()` also reads a literal.
- `substr(modified, 0, 10)`: no such function, and a substring is a weaker statement than a date.

== Out of scope

- The `|` pipe operator. It is a separate grammar decision.
- A `date` column in `mt ls`. The field is a filter first.

== Dogfood

`date(modified) == status.date` is the view "closed on the authored date", and `date(modified) == now()` is today. The function reads the file's mtime, so it doesn't need an index or a database.

== Goals

+ #Helps(adopter, to: keep-plain-files)[the date comes from the file itself, with no index or database].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
