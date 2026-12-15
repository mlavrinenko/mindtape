#import "../../utils/page.typ": page
#import "../../utils/ui.typ": terminal
#import "../../utils/site.typ": u

#let meta = (
  route: "/columns/stem-hash/",
  label: "The stem hash",
  title: "The stem hash",
  summary: "The short hash `mt ls` shows for each task, the `file` column, hyperlinks, and the interactive listing.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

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
never empty, and `not column.empty` always holds. It shows when you name it,
as in `--columns slug#,title,file`. It also shows when stdout isn't a terminal
and the format is `table`, because a saved stem hash could become ambiguous
once a new task's hash shares its prefix:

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
`mt find TERM…` is `mt ls` with each term turned into a case-insensitive
`lower(field).contains("term")` filter over `[ls] contains-fields`.
