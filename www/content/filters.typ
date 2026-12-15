#import "../utils/page.typ": page
#import "../utils/ui.typ": callout, commands, exit-code, terminal, terminal-ansi
#import "../utils/site.typ": u
#import "../utils/filter-function-notes.typ": filter-function-notes
#import "../utils/filter-field-notes.typ": filter-field-notes

// The fields and which of them sort come from `FIELDS`, `COLLECTIONS` and the
// declared field types, read back through filter-fields.json. A notes key that
// isn't a field there is filter only.
#let filter-fields = json("../generated/filter-fields.json").fields
#for field in filter-fields {
  assert(
    field.name in filter-field-notes,
    message: "www/utils/filter-field-notes.typ has no note for the filter field "
      + field.name,
  )
}
#let sorted-fields = filter-fields.filter(f => f.sortable).map(f => f.name)
#let unsorted-fields = (
  filter-field-notes.keys().filter(name => name not in sorted-fields)
)
#let field-rows = {
  let rows = ()
  for (name, note) in filter-field-notes {
    let sorts = name in sorted-fields
    if (
      rows.len() > 0 and rows.last().note == note and rows.last().sorts == sorts
    ) {
      rows.last().names.push(name)
    } else {
      rows.push((names: (name,), note: note, sorts: sorts))
    }
  }
  rows
}

#let meta = (
  route: "/filters/",
  label: "Filter language",
  title: "Filter language",
  summary: "The Typst expression language `mt ls` and `mt rm` use to select tasks, with its fields, words and functions.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

// Every block is a capture www/generate-reference.sh makes in
// examples/api-service, or in a git copy of it for touches().

Pass a Typst filter expression over task fields to `mt ls` and `mt rm`, or
write one in config for #link(u("/named-sets/#views"))[views], `[[tasks.rules]]`,
`[[on.flip]]`, `[[on.rm]]` and `[[on.add]]` hooks. Examples run in
`examples/api-service`:

#terminal-ansi("filters-open")

= Fields

#table(
  columns: 2,
  table.header([Field], [Value]),
  ..field-rows
    .map(row => (
      row.names.map(raw).join([, ]),
      if row.sorts { row.note } else [#row.note It doesn't sort.],
    ))
    .flatten(),

  [`derived.<name>`],
  [A field a #link(u("/rules/collectors/"))[collector] computes. A scalar
    compares and sorts. A list or record does not. An excluded collector reads
    `none`. Read a list's length with `.len()` or paths with `count_paths()`, a
    dict key with `derived.<name> != none and "key" in derived.<name>`, and a
    record field as `derived.<name>.<field>`.],

  [`x-<ns>`],
  [An extension field `[tasks.fields]` declares. Its `type` decides how it
    reads: text, number, boolean, list or dict. A boolean is `true` or `false`
    and orders false first. A list tests membership with `in`, as in
    `x-machine != none and "alpha" in x-machine`, and never equals a scalar. A
    dict tests keys with `in`, as in
    `x-goals != none and "product" in x-goals`. A dotted name reads a record
    leaf, as in `x-goals.product.effect`. An undeclared `x-` name fails the
    task file, a filter, a sort, a column and `mt set`, and the message points
    at `[tasks.fields]`.],
)

`status` is a dict, not the status name: compare `status.name == "wip"`.
`status.date`, `status.note` and `status.index` read the stamp parts. The same
three parts bind as `status_date`, `status_note` and `status_index`.

`task` is the current task record: it carries the task fields, collections,
`status` as a dict, `estimate`, `body`, `note`, `derived`, declared `x-<ns>`
slots and `terminal`, but not `status_date`, `status_note`, `status_index`,
`tasks`, `ready`, `blocked` or `exists`. `tasks` is the loaded set as an array
of task records. `.filter`, `.map`, `.len`, `.any` and `.all` read it, as in
`tasks.filter(t => t.terminal).len()`. `ready` and `blocked` are bare booleans,
not record keys.

When a field's `enum` references a dictionary, a dotted name reads one item
property. `x-assignee.kind == "human"` compares `kind`. A list property
reads with `x-assignee != none and "maintainer" in x-assignee.roles`, while
`x-assignee.roles == "maintainer"` is false. A list field reads
every item's property, so `x-reviewers != none and "maintainer" in
x-reviewers.roles` matches when any item does. Unknown properties fail config
load and list the dictionary's. A dotted name with no dictionary in its `enum`
fails with a hint to `enum = ["@dicts.<name>"]`.

A field name may contain `-` between letters or digits, as in `x-goals` and
`x-kind`. `[tasks.estimate] units` lists the units a task may carry. Read one
unit with `estimate.at("src-files", default: 0)`, or test it with
`"src-files" in estimate`.

`mt ls` shows a `file` column, but `file` isn't a field, and a filter that
uses it fails. Use `path`. `dir` is the folder part of `path`, with `/` on
every platform, empty only for a task at the project root.

= Operators

`==`, `!=`, `<`, `>`, `<=` and `>=` compare. `and`, `or` and `not` combine, and
parentheses group:

#terminal("filters-operators")

Values compare as Typst values: numbers as numbers, dates as dates, text as
text. `in` tests membership in a list or dictionary, and substring in text.
`none` is missing. An optional scalar, `status`, unset `x-<ns>` or excluded
`derived.<name>` reads `none`. `tags` and `links` are empty arrays, `estimate`
an empty dict, and `body` and `note` text, empty when unset. `x-kind == "bug"`
doesn't match a task with no `x-kind`, while `x-kind != "bug"` does, and
`x-kind == none` selects tasks without it. An ordering comparison against
`none` fails. Guard it with `x-kind != none and x-kind < "bug"`.

`not` flips the answer after a comparison. `not (field <= 2)` and `field > 2`
disagree when the field may be missing. The first filter below compares a
default `0`. The second guards the missing value and flips the result. The
Finished tasks have no estimate, and only the second filter lets them through:

#terminal("filters-missing")

`now()` is the current local instant, a Typst `datetime`. `date(now())` and
`datetime.today()` read its day. `ago("N unit")` subtracts a duration from the
pinned clock. Units are seconds, minutes, hours, days and weeks. `"3 hours"`
returns an instant; `"1 day"` returns midnight of that earlier day.
`modified >= ago("3 hours")` selects the last three hours, and
`modified >= ago("1 day") and modified < now()` selects files changed since
yesterday began. `MINDTAPE_NOW` pins the day and zeroes the time (see
#link(u("/config/"))[Environment variables]).

`start`, `reviewed`, `status.date` and `x-due` hold a day, a `datetime` without
a time. Compare them with `datetime.today()`, `date(now())` or
`datetime(year: 2026, month: 10, day: 1)`. They don't order against `now()`,
which carries a time. The `modified` timestamp and a `format = "date-time"`
field such as `x-reviewed.at` compare as instants with `now()` and clock-unit
`ago()`. `date(modified)` reads the day part, as in
`date(modified) == status.date`. A field with no date format compares as text.

= Functions

#let functions = json("../generated/filter-functions.json").functions
#let names = functions.map(f => f.name).sorted()
#assert(
  names == filter-function-notes.keys().sorted(),
  message: "www/utils/filter-function-notes.typ and www/generated/filter-functions.json disagree: "
    + names.join(", ")
    + " vs "
    + filter-function-notes.keys().sorted().join(", "),
)
// `0`, `1`, `2`, `1+` for a variadic one, `field` for a field binding, or
// `value` for a bare value.
#let arity(f) = if f.kind == "field" {
  "field"
} else if f.kind == "value" {
  "value"
} else if f.max_args == none {
  str(f.min_args) + "+"
} else if f.min_args == f.max_args {
  str(f.min_args)
} else {
  str(f.min_args) + "–" + str(f.max_args)
}
#table(
  columns: (auto, auto, 1fr),
  table.header([Name], [Arity], [Matches]),
  ..functions
    .map(f => (raw(f.name), raw(arity(f)), filter-function-notes.at(f.name)))
    .flatten(),
)

#commands("filters-functions")

#link(u("/filters/functions/"))[Functions in depth] covers text, time, the
dependency graph and git. Text fields read as Typst strings, so Typst string
methods apply directly. `mt find login` builds a case-insensitive
substring filter over `[ls] contains-fields`. The linked page shows the
expansion and the default haystack.

#terminal("filters-starts-with")

Two more test forms exist only in an #link(u("/hooks/add/"))[add hook]'s
`when`: `template == "name"`, `template != "name"` and `from_template("name")`
compare the template `mt add` used, and `old("field")` reads the task before
any add hook ran. The template tests are config errors anywhere else. `old()`
refuses outside an add `when`. `old("status")` reads the status name, and
`old("tags")` reads the tags joined as text.

`x-machine == "alpha"` compares a value; on a list it is false. To test a list
item, use `x-machine != none and "alpha" in x-machine`. Text matches `in` as a
substring.

`into("status")` matches when a change moves the task into that status. It
works only in an #link(u("/hooks/"))[`[[on.flip]]`] `when` and a task-scope
#link(u("/commit-rules/"))[`[[commits.rules]]`] entry, the only places a status
change exists. That page lists the task-scope commit functions.

`into_terminal()` matches when a flip moves the task into any status the
#link(u("/statuses/"))[legend] marks `terminal = true`. It works only in an
`[[on.flip]]` `when`, and a legend with no terminal status refuses it.

= Sort and limit

`--sort` takes `field`, `field:asc` or `field:desc`. Repeat it for tie breaks:
the first key is primary. Every field in the table sorts except
#unsorted-fields.map(raw).join([, ], last: [ and ]), and a derived list or
record does not. `body`, `note`, `terminal`, `derived`, the `status_*` aliases,
`tasks` and `exists` do not sort. An `x-<ns>` list sorts by joined text. A
declared record root does not sort, while a scalar or list leaf inside it does:
`--sort x-priority` suggests `x-priority.confidence`, and an open record has no
known leaf to suggest. `--sort links` says what it holds. A list of records has
no order. `ready` sorts ready, blocked, then terminal.
`derived.priority:up` is an error. `[ls] default-sort` takes the same specs.

`topo` and `blocks` produce ties, and a second `--sort` decides within each
level. `-n` cuts the list after the filter and the sort, keeping the top of
the order you asked for:

#commands("filters-sort")

= Without a filter

A bare `mt ls` tries the project's #link(u("/conditions/"))[`[[ls.rules]]`]
first, else the default view: `[ls] default-view`, or `[views.default]`. The
built-in default is `not terminal and (start == none or start <= date(now()))`.
It selects open tasks whose start date has passed or that have none. An empty
filter, `mt ls ''`, matches every task. A bare `mt rm` applies
`[rm] default-filter`, which is `terminal`.

Required fields use the same language. See
#link(u("/rules/"))[Required fields].

#callout("note")[
  `mt` compiles a filter once as a Typst query and calls it for each task. A
  filter reads task fields and the prelude's words. An import fails because the
  query has no project root.
]
