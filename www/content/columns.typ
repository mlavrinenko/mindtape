#import "../utils/page.typ": page
#import "../utils/ui.typ": terminal
#import "../utils/site.typ": u
#import "../utils/slices.typ": slice-block
#import "../utils/config-ref.typ": config-keys-table

#let meta = (
  route: "/columns/",
  label: "Columns",
  title: "Columns",
  summary: "Which columns `mt ls` prints, how a header resolves, and how a declared field becomes a column.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

#let schema = json("../generated/config-schema.json")

= Columns

Each column shows when its `[ls.columns.<name>] when` expression holds. The
expression uses the #link(u("/conditions/"))[condition language], and `mt`
evaluates it against the rows it's about to print. A built-in
column with no `when` never shows. An `x-` column with no `when` of its own
shows only when you name it, so a bare `mt ls` keeps its built-in look. A
#link(u("/config/#layers"))[config layer] replaces a `when` whole, so
`when = 'false'` hides a column.

A column name is one of the built-ins, or a field your config declares in
`[tasks.fields]`. `--columns x-machine` accepts a declared field,
and so does a view's `columns` and an `[[ls.rules]]` `columns` override. A
dotted path reads a leaf of a declared record, as in
`--columns x-goals.product.effect`. A dotted path into a record needs its key
quoted in `[ls.columns]`, because an unquoted dotted key nests tables instead
of naming one column:

#slice-block(
  "ls-config",
  ("dotted-column",),
  (("dotted-column", "a quoted dotted key names one leaf"),),
)

A column needs a declaration, always. A
name your config doesn't declare draws the nearest declared one as a
hint, or names the table to declare when nothing is near. A dotted path
whose root it doesn't declare names the table to declare. A declared record root draws a leaf to name instead, because
`--columns x-goals` would print an empty column. A list of records has no
column at all: a dotted path doesn't descend into a list, and its refusal
points at a filter or a sort.

An `x-` column's header is the shortest suffix of its key that no other column
in the table shares, with the `x-` prefix dropped:

#table(
  columns: 2,
  table.header([Column], [Header]),
  [`x-machine`], [`MACHINE`],
  [`x-goals.product.readable-tasks.effect`], [`EFFECT`],
  [`x-goals.product.effect` beside `x-goals.process.effect`],
  [`PRODUCT.EFFECT`, `PROCESS.EFFECT`],

  [`x-b.c` beside `x-a.b.c`], [`X-B.C`],
  [`x-status` beside the built-in `status`], [`X-STATUS`],
)

Set `[ls.columns.<key>] label` to head the column with your own word instead.
The label prints as written, and the suffix rule then applies only to a column
with no label. Config load refuses a label that reads the same as another
column's header, ignoring case, and names both columns. A built-in column keeps
its header, and config load refuses a label there.
#link(u("/config/extension-fields/"))[Extension fields] shows the key.

The header is for a reader. `--format csv` emits the column under its key
instead, which is stable and unambiguous.

An `x-` column's cell renders by the field's declared `type`: a number as its
digits, a `bool` as `true` or `false`, a `date` through `[ls] date-format`, a
list joined with commas, and a `string` as written. A task with no value for
the field leaves the cell blank, as a built-in column's is.

The built-in expressions: `slug#` and `title` are `true`. `status`, `priority`
and `due` are `nonempty()`. `x-assignee` is `contested()`, so it shows when a
project declares the field and the rows disagree about it. `ready` is
`blocked()`. Naming the `x-assignee` column doesn't show it. Set
`[ls.columns.x-assignee] when = 'true'` for that.

`why`, `children` and `progress` are `named()`, so they show only when you ask
for them. `why` lists the unfinished blocking targets each task waits on, with
their status. `mt ls blocked --columns title,why` tells you what to unblock
without reading any links, and `--json` includes `why` on every task.
`children` counts a task's `parent` children, and `progress` shows the
finished count, as `3/5`. See #link(u("/links/"))[Parents and progress].

= The stem hash

The `slug#` column is the task's stem hash. It's the shortest prefix, at least
three characters long, of a hash of the
#link(u("/concepts/#identity"))[filename stem] that no other task's hash
shares. `mt` hashes every task the project loads, closed ones included, so a
task has the same stem hash in every listing, filtered or not. The hash
changes when `mt mv` gives the task a new stem. It grows a character when a
new task's hash shares its prefix, so `mt` refuses an old hash rather than
pick another task. A hash also grows past any stem or filter word it would
spell, so neither can capture it.

Every command that takes a `<task>` accepts a stem hash, and so does each
`mt link` target. A path or an exact stem wins, and `mt` tries the input as a stem hash only when no stem matches.
`mt rm` also takes filters, so it reads a filter word such as `ready`, a
field, a view or a status as a filter before it tries a stem hash. `mt`
refuses a stem hash that more than one task shares, and the refusal gives
each task's stem and hash.

`file` is the task's path, relative to the working directory and in your
platform's #link(u("/cli/#paths"))[separator]. Its cell is
never empty, so `nonempty()` can't hide it. It shows when stdout isn't a
terminal, because a saved stem hash could become ambiguous once a new task's
hash shares its prefix. On a terminal it shows when you name it, as in
`--columns slug#,title,file`:

#terminal("ls-file-when")

`file` is for display, and a filter can't read it. The
#link(u("/filters/"))[`path`] field gives the path from the project root.
`--format path` prints the same cell as `file`, and
#link(u("/schema/"))[Schema] describes what the JSON and CSV formats contain.

`--hyperlinks always`, or `[ls] hyperlinks`, turns the `slug#` column, and
`file` when shown, into OSC 8 links to `[ls] hyperlink-target` (default
`file://{abs}`). Each link is a URI, so it uses `/` and percent-encodes a
space, whatever `--path-separator` says. On Windows the default reads
`file:///C:/proj/tasks/a.typ`, and a UNC path sets its server as the host.
`--hyperlinks auto` turns them on for a terminal whose `TERM` isn't `dumb`. The default is `never`, because a terminal without OSC 8 support
can print the link as garbage.

`mt ls -i` keeps the table open and reads keys. Type a stem hash to highlight
the tasks whose hash starts with it. `Enter` opens the first highlighted task
with `mt go`, and `Ctrl+Enter` opens every listed task. `Space` reloads, and
`Esc` or `Ctrl+C` quits. It needs a terminal and the table format.
`mt find TERM…` is `mt ls` with each term turned into a `contains()` filter.
