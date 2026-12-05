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
`condition`. It applies the entry's `import-views` from left to right, each
view replacing the facets it sets, and then the entry's own `filter`, `sort`
and `columns`. A matched entry ignores the default view.

#config-keys-table(json("../generated/config-schema.json"), "ls.rules")

`mt` checks each entry when it loads the config. `condition` must parse and
may use only the functions below, so a task field there is an error. Each
`import-views` entry must refer to a declared view, and each override must be
valid.

A `condition` and a column's `when` share one condition language. It has the
operators of the #link(u("/filters/"))[filter language], but it reads facts
about the run instead of task fields:

#table(
  columns: 2,
  table.header([Function], [Value]),
  [`on_branch("glob")`],
  [Whether the current git branch matches the glob. `false` outside a git repository or on a detached `HEAD`.],

  [`tty()`], [Whether stdout is a terminal.],

  [`stdin_tty()`], [Whether stdin is a terminal.],

  [`env("NAME")`], [The environment variable, or `""` when it's unset.],
  [`weekday()`], [Today's ISO weekday, from `1` (Monday) to `7` (Sunday).],
  [`now()`], [Today's ISO date, the same date the filter language reads.],
  [`format()`],
  [The `--format` value (`table`, `json`, `csv`, `path` or `path0`), or `""` outside a listing.],

  [`nonempty()`], [Whether any cell in this column has text.],
  [`contested()`],
  [Whether the rows have different values in this column. A blank cell counts as a value, and one row is never contested.],

  [`named()`],
  [Whether the caller named this column in `--columns`, a view's `columns` or an `[[ls.rules]]` override.],

  [`blocked()`],
  [Whether the listing contains a blocked task. The filter field `blocked` is about one task.],

  [`true`, `false`], [Constants.],
)

`nonempty()`, `contested()`, `named()` and `blocked()` describe the column
`mt` is deciding. In an `[[ls.rules]]` condition `mt` isn't deciding a column,
so they're `false` there, and a rule can't pick its columns from `named()`.

`tty()` and `stdin_tty()` answer different questions. A harness can show output
on a terminal and still hand its shell `/dev/null`. A policy about a person who
can answer a prompt reads both: `!tty() || !stdin_tty()`.

`on_branch()`, `tty()`, `stdin_tty()`, the four column functions, `true` and
`false` are booleans, written bare (`!tty()`). `env()`, `weekday()`, `now()`
and `format()` are values, so they go in a comparison. Either side of a
comparison may be a value or a literal, as in `weekday() >= 6` or
`"review" == env("MODE")`. You can't compare `true` or `false`.

In `examples/api-service` no rule matches, so a bare `mt ls` applies the
default view. The line under the table says where the rows came from:
#link(u("/cli/ls/#the-footer"))[The footer].
