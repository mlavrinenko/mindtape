#import "../utils/page.typ": page
#import "../utils/site.typ": u
#import "../utils/ui.typ": terminal
#import "../utils/config-ref.typ": config-keys-table

#let meta = (
  route: "/conditions/",
  label: "Conditions",
  title: "Conditions",
  summary: "The condition language `[[ls.rules]]`, a column's `when` and `[add] verify-when` share.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

= Conditional rules

With `[[ls.rules]]`, a bare `mt ls` picks its listing from where it runs: the
git branch, whether stdout is a terminal, an environment variable or the day.
`mt ls` uses the first entry whose `condition` holds or that has no
`condition`. An empty or whitespace-only condition always matches. It applies
the entry's `import-views` from left to right, each
view replacing the facets it sets, and then the entry's own `filter`, `sort`
and `columns`. A matched entry ignores the default view.

#config-keys-table(json("../generated/config-schema.json"), "ls.rules")

`mt` checks each entry when it loads the config. `condition` must compile as a
condition expression over the ambient record, and a task field there is an
error. An unknown name, a wrong type and a bad column key fail config load at
the author's line and column. Each `import-views` entry must refer to a
declared view, and each override must be valid.

A `condition` and a column's `when` share one condition language. A condition
is a Typst expression that answers a `bool` and reads facts about the run
instead of task fields. It uses the operators and methods of the
#link(u("/filters/"))[filter language]:

#table(
  columns: (auto, 1fr),
  table.header([Field], [Holds]),
  [`branch`],
  [The current git branch name, or `none` outside a git repository or on a
    detached `HEAD`.],

  [`tty`], [Whether stdout is a terminal.],
  [`stdin-tty`], [Whether stdin is a terminal.],
  [`today`],
  [Today's date as a `datetime`. `today.weekday()` is `1` (Monday) through `7`
    (Sunday), and `today < datetime(year: 2026, month: 12, day: 31)` orders
    dates.],

  [`format`],
  [The active format name: `table`, `csv`, `json`, `path` or `path0`. It is
    `""` outside a listing.],

  [`env`],
  [The process environment as a dictionary. An unset variable is absent, and
    `env.at("CI", default: "")` reads it with a default.],

  [`column`],
  [The listing facts for the column `mt` is deciding: `empty`, `contested`,
    `named` and `blocked`.],
)

`on_branch("glob")` is a prelude function over `branch`. It takes one string
literal, matches the branch with the same glob matcher `derive-tags` uses, and
answers `false` outside a git repository or on a detached `HEAD`. A malformed
glob fails config load, and Typst strings have no glob matching.

`column.empty` is true when no cell of the column carries text. The non-empty
test is `not column.empty`. `column.contested` is true when the rows disagree
about the cell text. A blank counts as a value, and one row is never contested.
`column.named` is true when the caller asks for the column by name:
`--columns`, a view's `columns` or an `[[ls.rules]]` `columns` override.
`column.blocked` is true when at least one listed task waits on an unmet
dependency, and it reads the same for every column. An `[[ls.rules]]`
condition resolves no column: `column.empty` is `true` there, while
`column.contested`, `column.named` and `column.blocked` are `false`. A rule
can't pick its columns from `column.named`.

`tty` and `stdin-tty` answer different questions. A harness can show output on
a terminal and still hand its shell `/dev/null`. A policy about a person who
can answer a prompt reads both: `not tty or not stdin-tty`.

Write a `bool` bare (`not tty`), or compare a value with a literal or another
value: `today.weekday() >= 6`, `format == "json"` or
`"review" == env.at("MODE", default: "")`. Text reads as a Typst string, so
case-insensitive search calls a Typst function and a string method:
`branch != none and lower(branch).contains("release")`. `regex("…")` builds a
pattern for `.contains(...)`, and arrays and dictionaries have their Typst
methods. Standard Typst functions and types such as `lower`, `regex` and
`datetime` are available, and a task field is an error. A condition must answer
a `bool`.

In `examples/api-service` no rule matches, and a bare `mt ls` applies the
default view. #link(u("/cli/ls/#the-footer"))[The footer] says where the rows
came from.
