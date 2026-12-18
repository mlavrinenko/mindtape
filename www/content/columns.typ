#import "../utils/page.typ": page
#import "../utils/ui.typ": terminal
#import "../utils/site.typ": u
#import "../utils/slices.typ": slice-block
#import "../utils/config-ref.typ": config-keys-table

#let meta = (
  route: "/columns/",
  label: "Columns",
  title: "Columns",
  summary: "Which columns `mt ls` prints, how a header resolves, and how a declared or derived field becomes a column.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

#let schema = json("../generated/config-schema.json")

= Columns

Each column shows when its `[ls.columns.<name>] when` expression holds. The
expression uses the #link(u("/conditions/"))[condition language], and `mt`
evaluates it against the rows it's about to print. A built-in
column with no `when` never shows. A declared column with no `when` of its own
shows only when you name it, so a bare `mt ls` keeps its built-in look. A
#link(u("/config/#layers"))[config layer] replaces a `when` whole, so
`when = 'false'` hides a column.

A column name is one of the built-ins, a field your config declares in
`[tasks.fields]`, or a `derived.<name>` a
#link(u("/rules/collectors/"))[collector] computes. `--columns x-machine`
accepts a declared field, and so does a view's `columns` and an `[[ls.rules]]`
`columns` override. A dotted path reads a leaf of a declared record, as in
`--columns x-goals.product.effect`, and `--columns derived.goals.effect` reads
a leaf of a record a collector returns. A dotted path into a record needs its
key quoted in `[ls.columns]`, because an unquoted dotted key nests tables
instead of naming one column:

#slice-block(
  "ls-config",
  ("dotted-column",),
  (("dotted-column", "a quoted dotted key names one leaf"),),
)

A column needs a declaration, always. A
name your config doesn't declare draws the nearest declared one as a
hint, or names the table to declare when nothing is near. A dotted path
whose root it doesn't declare names the table to declare. A declared record root draws a leaf to name instead, because
`--columns x-goals` would print an empty column, and a collector's record root
draws one the same way. A list of records has no column at all: a dotted path
doesn't descend into a list, and its refusal points at a filter or a sort.

A declared column's header is the shortest suffix of its key that no other
column in the table shares, with the `x-` prefix dropped. A `derived.<name>`
column takes the same rule, so `derived.priority` reads `PRIORITY`:

#let examples = json("../generated/header-examples.json").examples

#table(
  columns: (1fr, 1fr),
  table.header([Column], [Header]),
  ..examples
    .map(e => (
      if e.at("built_in", default: false) {
        raw(e.keys.at(0)) + [ beside the built-in ] + raw(e.keys.at(1))
      } else {
        e.keys.map(k => raw(k)).join([ beside ])
      },
      e.headers.map(h => raw(h)).join(", "),
    ))
    .flatten(),
)

Set `[ls.columns.<key>] label` to head the column with your own word instead.
The label prints as written, and the suffix rule then applies only to a column
with no label. Config load refuses a label that reads the same as another
column's header, ignoring case, and names both columns. A built-in column keeps
its header, and config load refuses a label there.
#link(u("/config/extension-fields/"))[Extension fields] shows the key.

The header is for a reader. `--format csv` emits the column under its key
instead, which is stable and unambiguous.

A declared column's cell renders by its declared type: a number as its digits,
a `bool` as `true` or `false`, a `date` through `[ls] date-format`, a list
joined with commas, and a `string` as written. An `x-` column reads the `type`
in `[tasks.fields]`, and a `derived.<name>` column reads the collector's
`returns`. A task with no value for the field leaves the cell blank, as a
built-in column's is.

A date field is the case worth a declaration. `[tasks.fields.x-due]` with
`type = "date"` gives `mt ls` a `DUE` column, `--sort x-due` an order, and
`x-due < now()` a filter, and its `display` rule colors the cell without
changing the value a filter, a sort, `--json` or CSV reads. The core carries no
date field. A date column needs the declaration.

== The built-in columns

#let whens = json("../generated/ls-column-whens.json").columns
#let column-notes = (
  "slug#": [The stem hash, which addresses the task. See #link(u("/columns/stem-hash/"))[The stem hash].],
  status: [The status glyph and label.],
  ready: [Whether the task waits on an unfinished dependency. It shows only when one does.],
  "x-assignee": [Who works the task. It shows only when the rows disagree, and naming it doesn't show it: set `[ls.columns.x-assignee] when = 'true'` for that.],
  title: [The title.],
  why: [The unfinished blocking targets the task waits on, with their status. `mt ls blocked --columns title,why` tells you what to unblock without reading any links, and `--json` includes `why` on every task.],
  children: [How many tasks carry an edge of the `hierarchy`-role kind (`parent` by default) to this one.],
  progress: [The finished count of those children, as `3/5`. See #link(u("/links/"))[Parents and progress].],
  file: [The task's path, relative to the working directory. See #link(u("/columns/stem-hash/"))[The stem hash].],
)
#let names = whens.map(c => c.name).sorted()
#assert(
  names == column-notes.keys().sorted(),
  message: "www/content/columns.typ's column-notes and www/generated/ls-column-whens.json disagree: "
    + names.join(", ")
    + " vs "
    + column-notes.keys().sorted().join(", "),
)
#table(
  columns: (auto, auto, 1fr),
  table.header([Column], [`when`], [Shows]),
  ..whens
    .map(c => (raw(c.name), raw(c.when), column-notes.at(c.name)))
    .flatten(),
)
