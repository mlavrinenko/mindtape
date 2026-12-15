#import "../utils/page.typ": page
#import "../utils/ui.typ": callout, commands, exit-code, terminal, terminal-ansi
#import "../utils/site.typ": u
#import "../utils/filter-function-notes.typ": filter-function-notes
#import "../utils/filter-field-notes.typ": filter-field-notes

// The fields and which of them sort come from `FIELDS`, `COLLECTIONS` and
// `is_sort_field`, read back through filter-fields.json. A notes key that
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
  summary: "The expression language `mt ls` and `mt rm` use to select tasks, with its fields, operators and functions.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

// Every block is a capture www/generate-reference.sh makes in
// examples/api-service, or in a git copy of it for touches().

A filter is a boolean expression over task fields. You pass
one to `mt ls` and `mt rm`, and write one in config for
#link(u("/named-sets/#views"))[views], `[[tasks.rules]]`, `[[on.flip]]`,
`[[on.rm]]` and `[[on.add]]` hooks. The examples on this page ran in `examples/api-service`, a
sample backend project's backlog:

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
    compares and sorts. A list or record does not. Read a list's length with
    `len()` or its paths with `count_paths()`, and read a record field as
    `derived.<name>.<field>`.],

  [`x-<ns>`],
  [An extension field `[tasks.fields]` declares. Text, a number or a boolean compares like any field, and the declared `type` decides which of the three it reads as. A boolean is `true` or `false`, orders false before true, and reads a literal that spells one of the two. A list equals nothing, so use `has(field, value)` to read it, and it sorts by its joined text. A dict takes only `has()` and `miss()`. A dotted name reads a leaf of a declared record, as in `x-goals.product.effect`. An undeclared `x-` name fails: the task file, a filter, a sort, a column and `mt set` all refuse it, and the message names `[tasks.fields]`.],
)

When a field's `enum` references a dictionary, a dotted name reads one of the
item's properties. `x-assignee.kind` is the `kind` property of the item the
task's `x-assignee` names, and `x-assignee.kind == "human"` compares it. A list
property takes `has()`. `has(x-assignee.roles, "maintainer")` matches when the
item holds the role, and `x-assignee.roles == "maintainer"` is false. A list
field reads the property of every item: `has(x-reviewers.roles, "maintainer")`
matches when any item holds the role. An unknown property fails the config load
and lists the dictionary's properties. A dotted name on a field whose `enum`
references no dictionary fails with a hint to `enum = ["@dicts.<name>"]`.

A field name may contain `-` between two letters or digits, as in
`estimate.src-files` and `x-goals`. Any other `-` is a minus sign. If you set
`[tasks.estimate] units`, a filter may use only those units.

`mt ls` shows a `file` column, but `file` isn't a field, and a filter that
names it fails. Use `path`. `dir` is the folder part of `path`, from the
project root with `/` on every platform. It is empty only for a task at the
project root itself.

= Operators

`==`, `!=`, `<`, `>`, `<=` and `>=` compare. `&&`, `||` and `!` combine, and
parentheses group:

#terminal("filters-operators")

The left side of a comparison is a field or a count. The right side is a
literal, `now()`, `ago("...")`, another field or a count. Two numbers compare
as numbers.

A field the task doesn't have is unequal to every value and orders against
none. `x-kind != "bug"` matches a task with no `x-kind`, while `x-kind == "bug"` and
`x-kind < "bug"` don't, so `==` and `!=` split the backlog in two with nothing
left over. `miss(field)` selects the tasks without the field.

`!` flips the answer after the comparison, so `!(field <= 2)` isn't
`field > 2`. The finished tasks here have no estimate, and only the second
filter lets them through:

#terminal("filters-missing")

`now()` is the current instant, `YYYY-MM-DDTHH:MM:SS`. `ago("1 day")` is the
date one calendar day before today, so `modified >= ago("1 day") && modified <
now()` is yesterday. A span with hours, minutes or seconds resolves to a
timestamp instead, so `modified >= ago("3 hours")` is the last three hours.
`stale()`, `now()`'s date part, `ago()`'s calendar part and a `display` rule's
`datetime.today()` read the same date, which `MINDTAPE_NOW` pins (see
#link(u("/config/"))[Environment variables]).

A `date` field compares as a day, so a `date-time` literal, `now()` included,
truncates to its date: `x-due == now()` holds on the due day, and `x-due <
now()` still means overdue. A clock-unit `ago()` is the exception: it stays an
instant, so `modified >= ago("3 hours")` keeps its time of day. A `date-time`
field compares as an instant, so `x-reviewed.at < now()` holds for a review at
08:00 today, and a `date` literal reads as its start of day. A field with no
date format compares as text.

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
// `0`, `1`, `2`, `1+` for a variadic one, or `field` for a field binding.
#let arity(f) = if f.kind == "field" {
  "field"
} else if f.max_args == none {
  str(f.min_args) + "+"
} else if f.min_args == f.max_args {
  str(f.min_args)
} else {
  str(f.min_args) + "–" + str(f.max_args)
}
#table(
  columns: (auto, auto, 1fr),
  table.header([Function], [Arity], [Matches]),
  ..functions
    .map(f => (raw(f.name), raw(arity(f)), filter-function-notes.at(f.name)))
    .flatten(),
)

#commands("filters-functions")

#link(u("/filters/functions/"))[Functions in depth] covers four of them.

#terminal("filters-starts-with")

Two more test forms exist only in an #link(u("/hooks/add/"))[add hook]'s
`when`. `template == "name"` and `template != "name"` compare the template
`mt add` used, `from_template("name")` is the same test as `==`, and
`old("field")` reads the task before any add hook ran. The three template
tests are config errors anywhere else. `old()` refuses outside an add `when`.

One field may have `"alpha"` on one task and `("alpha", "gamma")` on
another. `x-machine == "alpha"` matches only the first, and
`has(x-machine, "alpha")` matches both.

`into("status")` matches when a change moves the task into that status. It
works only in an #link(u("/hooks/"))[`[[on.flip]]`] `when` and in a task-scope
#link(u("/commit-rules/"))[`[[commits.rules]]`] entry, because those are the
only places a status change exists. That page lists the other functions a
task-scope commit rule reads.

`into_terminal()` matches when a flip moves the task into any status the
#link(u("/statuses/"))[legend] marks `terminal = true`. It works only in an
`[[on.flip]]` `when`, and a legend with no terminal status refuses it.

= Sort and limit

`--sort` takes `field`, `field:asc` or `field:desc`. Repeat it to add keys:
the first key is primary, and each later key breaks a tie. Every field in the table sorts except
#unsorted-fields.map(raw).join([, ], last: [ and ]). An `x-<ns>` list sorts by its joined
text. A declared record root has no order, so `--sort x-goals` draws a leaf
to name instead, as `--columns` does. A list of records has none either, so
`--sort links` names what the field holds. `ready` sorts too: ready, then blocked,
then terminal. Any other direction, such as `derived.priority:up`, is an error.
`[ls] default-sort` takes the same specs.

`topo` and `blocks` produce ties, so a second `--sort` decides within each
level. `-n` cuts the list after the filter and the sort, so it keeps the top
of the order you asked for:

#commands("filters-sort")

= Without a filter

A bare `mt ls` tries the project's
#link(u("/conditions/"))[`[[ls.rules]]`] first. If none matches,
it applies the default view: the view `[ls] default-view` names, or
`[views.default]`. The built-in default view is
`!terminal && (miss(start) || start <= now())`, the open tasks whose start
date has passed or that have none. An empty filter, `mt ls ''`, matches every
task. A bare `mt rm` applies `[rm] default-filter`, which is `terminal`.

Required fields use the same language. See
#link(u("/rules/"))[Required fields].

#callout("note")[
  `mt` parses a filter and walks the parse tree itself. A filter never runs as
  code.
]
