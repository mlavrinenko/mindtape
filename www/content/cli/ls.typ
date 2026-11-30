#import "../../utils/cli-ref.typ": cli-command, cli-page
#import "../../utils/config-ref.typ": config-keys-table
#import "../../utils/site.typ": u
#import "../../utils/ui.typ": terminal

#show: cli-page.with("ls")

`mt ls` lists your tasks. Give it a #link(u("/filters/"))[filter], a sort and
a limit, or an `@name` #link(u("/named-sets/"))[view] that sets all three. A
bare `mt ls` uses the first matching `[[ls.rules]]` entry, described below, or
else the default view. `mt ls ''` lists every task.

`mt ls` lists task sources, so a file in a template directory, under a
reserved `.mindtape` or `.git` component, or at a symlink is not in the
listing. A tracked file stays listed when an ignore rule matches it, and an
untracked ignored file does not.
#link(u("/concepts/#which-files-count-as-tasks"))[Which files count as tasks]
defines the set.

`--sort` also takes a scalar `derived.<name>` a project's
#link(u("/config/#derived-fields"))[collector] computes. `mt ls` refuses a
derived field that is a list or a record.

Filter, sort and columns are the three facets of a listing. An `[[ls.rules]]` entry,
a view and a command-line argument each set only the facets they name.

- A filter argument replaces the filter and keeps the sort and columns of the
  rule or view underneath.
- `--sort` replaces the sort.
- `--columns` replaces the columns.
- A bare `@view` argument replaces each facet that view sets.
- `@default` stands for the default view's facets.

The default view's facets are empty unless your project changes that view,
so `--columns @default --sort @default` gets you the built-in columns and
sort:

#terminal("ls-default")

#cli-command("ls")

= Paging

`-n` cuts the list after the sort, and `--skip` drops rows before `-n` cuts.
So `mt ls -n 20 --skip 20` is the second page of 20. A cut table says how many
rows it hid and prints the command for the next page, with your filter and
flags kept and `--skip` advanced. It also keeps how you picked the project, an
`@name` or a `-w` path, so you can paste it from any directory:

#terminal("ls-cut")

`--json` reports the same facts in `truncated`: `shown`, `total` and
`next_skip`, or `null` for a complete listing. #link(u("/schema/"))[Schema]
describes the JSON, and #link(u("/agents/"))[For AI agents] shows how to page
through it.

= Columns

Each column shows when its `[ls.columns.<name>] when` expression holds. The
expression uses the condition language described under Conditional rules
below, and `mt` evaluates it against the rows it's about to print. A built-in
column with no `when` never shows. An `x-` column with no `when` of its own
shows only when you name it, so a bare `mt ls` keeps its built-in look. A
#link(u("/config/#layers"))[config layer] replaces a `when` whole, so
`when = 'false'` hides a column.

A column name is one of the built-ins, or an `x-<ns>` field your config
declares in `[tasks.fields]`. `--columns x-machine` accepts a declared field,
and so does a view's `columns` and an `[[ls.rules]]` `columns` override. A
dotted path reads a leaf of a declared record, as in
`--columns x-goals.product.effect`. A column needs a declaration, always. An
`x-` name your config doesn't declare draws the nearest declared one as a
hint, and a dotted path whose root it doesn't declare names the table to
declare. A declared record root draws a leaf to name instead, because
`--columns x-goals` would print an empty column. A list of records has no
column at all: a dotted path doesn't descend into a list, and its refusal
points at a filter or a sort. A `[tasks.fields.kind]` entry narrows the field,
not a column, because `kind` is a core field and only your own `x-` fields
reach the renderer.

An `x-` column's header is the shortest suffix of its key that no other column
in the table shares, with the `x-` prefix dropped. `x-machine` reads `MACHINE`,
and a lone `x-goals.product.readable-tasks.effect` reads `EFFECT`. Two columns
ending in `effect` lengthen together, so `x-goals.product.effect` and
`x-goals.process.effect` read `PRODUCT.EFFECT` and `PROCESS.EFFECT`. A column
that runs out of segments falls back to its full key, `x-` prefix included:
`x-b.c` beside `x-a.b.c` reads `X-B.C`, and `x-status` beside the built-in
`status` reads `X-STATUS`.

Set `[ls.columns.<key>] label` to head the column with your own word instead.
The label prints as written, and the suffix rule then applies only to a column
with no label. Config load refuses a label that reads the same as another
column's header, ignoring case, and names both columns. A built-in column keeps
its header, and config load refuses a label there.
#link(u("/config/#extension-fields"))[Extension fields] shows the key.

The header is for a reader. `--format csv` emits the column under its key
instead, which is stable and unambiguous.

An `x-` column's cell renders by the field's declared `type`: a number as its
digits, a `bool` as `true` or `false`, a `date` through `[ls] date-format`, a
list joined with commas, and a `string` as written. A task with no value for
the field leaves the cell blank, as a built-in column's is.

The built-in expressions: `slug#` and `title` are `true`. `status`, `priority`
and `due` are `nonempty()`. `assignee` is `contested()`, so it shows when the
rows have different assignees. `ready` is `blocked()`. Naming the `assignee`
column doesn't show it. Set `[ls.columns.assignee] when = 'true'` for that.

`why`, `children` and `progress` are `named()`, so they show only when you ask
for them. `why` lists the unfinished blocking targets each task waits on, with
their status. `mt ls blocked --columns title,why` tells you what to unblock
without reading any links, and `--json` includes `why` on every task.
`children` counts a task's `parent` children, and `progress` shows the
finished count, as `3/5`. See #link(u("/links/"))[Parents and progress].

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

= Conditional rules

With `[[ls.rules]]`, a bare `mt ls` picks its listing from where it runs: the
git branch, whether stdout is a terminal, an environment variable or the day.
`mt ls` uses the first entry whose `condition` holds or that has no
`condition`. It applies the entry's `import-views` from left to right, each
view replacing the facets it sets, and then the entry's own `filter`, `sort`
and `columns`. A matched entry ignores the default view.

#config-keys-table(json("../../generated/config-schema.json"), "ls.rules")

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

The line under a table leads with how many of the project's tasks it shows,
then says where the rows came from. A view or a narrowing `[[ls.rules]]` entry
names the filter it applied, as in
`3 of 12 tasks · default view (!terminal && (miss(start) || start <= now()))`.
The footer shows a view's `description` in place of the filter, as in
`3 of 12 tasks · agent view (Open tasks an agent can take)`. When a rule sets
the sort, its name follows, as in `3 of 12 tasks · inbox view · release sort`.
A filter you typed reads `1 of 4 tasks · your filter`, and `mt ls --json` says
where each facet came from. The line wraps at the terminal width, and the count
stays on the line the table ends on. An empty
listing adds a `hint:` line. It names `mt ls ''` for every task and
`mt config show --resolved` for a saved view. In `examples/api-service` no rule
matches,
so a bare `mt ls` applies the default view:

#terminal("ls")

A task file that fails to load gets a warning naming it, and the line under
the table counts it last, as in `1 of 2 tasks · your filter · 1 broken`.
`mt ls` still lists the rest and exits 0. `mt check` fails on a broken file.
A Typst warning repeated in the same message prints once, with its count and
files. `-v` lists every site.
