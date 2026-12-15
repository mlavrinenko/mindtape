#import "../utils/page.typ": page
#import "../utils/site.typ": u
#import "../utils/ui.typ": terminal
#import "../utils/config-ref.typ": config-keys-table
#import "../utils/condition-function-notes.typ": condition-function-notes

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

#let functions = json("../generated/condition-functions.json").functions
#let names = functions.map(f => f.name).sorted()
#assert(
  names == condition-function-notes.keys().sorted(),
  message: "www/utils/condition-function-notes.typ and www/generated/condition-functions.json disagree: "
    + names.join(", ")
    + " vs "
    + condition-function-notes.keys().sorted().join(", "),
)
#table(
  columns: (auto, auto, 1fr),
  table.header([Name], [Kind], [Value]),
  ..functions
    .map(f => (
      raw(
        if f.kind == "value" { f.name } else if f.min_args > 0 {
          f.name + "(\"…\")"
        } else { f.name },
      ),
      raw(f.kind),
      condition-function-notes.at(f.name),
    ))
    .flatten(),
  [`true`, `false`], [bool], [Constants.],
)

`nonempty()`, `contested()`, `named()` and `blocked()` describe the column
`mt` is deciding. In an `[[ls.rules]]` condition `mt` isn't deciding a column,
so they're `false` there, and a rule can't pick its columns from `named()`.

`tty()` and `stdin_tty()` answer different questions. A harness can show output
on a terminal and still hand its shell `/dev/null`. A policy about a person who
can answer a prompt reads both: `!tty() || !stdin_tty()`.

Write a `bool` bare (`!tty()`). Either side of a comparison takes a `value` or
a literal, as in `weekday() >= 6` or `"review" == env("MODE")`. A bool has no
comparison.

In `examples/api-service` no rule matches, so a bare `mt ls` applies the
default view. #link(u("/cli/ls/#the-footer"))[The footer] says where the rows
came from.
