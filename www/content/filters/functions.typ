#import "../../utils/page.typ": page
#import "../../utils/ui.typ": callout, commands, exit-code, terminal
#import "../../utils/site.typ": u

#let meta = (
  route: "/filters/functions/",
  label: "Functions in depth",
  title: "Functions in depth",
  summary: "The filter words and Typst built-ins that read more than a task's own fields: text, time, the dependency graph and git.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

#link(u("/filters/"))[Filter language] lists every field and name. This page
covers text, time, the dependency graph and git, with examples from
`examples/api-service`.

= Text

Text fields are Typst strings, with all string methods.
`lower(title).contains("login")` searches ignoring case,
`lower(title).starts-with("fix")` tests a prefix, and
`title.contains(regex("^Add "))` tests a regex. `split()`,
`trim(regex("[^\\p{L}\\p{N}]"))`, `first(default: "")`, `upper()` and `len()`
work as Typst defines them. `body` is prose, `note` joins link notes, and
`tags` is an array: `"auth" in tags` tests an exact item, while
`tags.join(" ").contains("auth")` searches joined text.

`mt find login` builds this filter. Each term is a case-insensitive substring
test over `[ls] contains-fields`, joined with `or`. Terms join with `and`. The
default haystack is `title`, `id` and `body`, and a hand-written filter ignores
that key.

#terminal("filters-find")

A dictionary binds as an array of entries. A `fold` dictionary lowercases each
entry. `lower(word) in verbs` matches it ignoring case. An `exact` dictionary
keeps its spelling. `word in strict` matches it exactly.

#commands("filters-strings")

`api-service` extends the #link(u("/packs/"))[`mindtape:tasks`] pack, which
declares the `verbs` dictionary. Without the pack, use the built-in
`mindtape-verbs`, or declare your own `[dicts.verbs]`.

`split()` splits on whitespace, and `trim(regex("[^\\p{L}\\p{N}]"))` strips
edge punctuation. A title that opens with a code span, such as
#raw("`mt ls` prints paths"), leaves `mt` as its first word. The regex test
#raw("title.contains(regex(\"^`\"))") accepts that title.

Typst reports a wrong name or value before a task runs, with its line and
column. A missing value is `none`. Guard a text call on it with `!= none`. A
misspelled dictionary name fails as an unknown variable, as `verb` does below.
`mt ls` exits #exit-code("filters-unknown-dict"):

#terminal("filters-unknown-dict")

`mt` compiles saved filters when the config loads. A bad view or rule fails by
name before any listing. An undeclared status name fails too.
`status.name == "wpi"` suggests `wip`.

= Dependencies and counts

`ready`, `blocked` and `terminal` are bare booleans. `ready` matches an open
task whose blocking dependencies are terminal and whose
#link(u("/wait-on-upstream/"))[`waits-on` checkers] pass. `blocked` matches an
open task with an unfinished dependency, including a missing one, or a checker
that waits or can't tell. A terminal task is neither, and `terminal` matches
it. `task.terminal` reads the same boolean on a record, and
`tasks.filter(t => t.terminal)` reads it across the set. `mt ls` lists ready
tasks first.

The `why` column lists what each blocked task waits on:

#terminal("filters-blocked")

`tasks` is the loaded set as an array of task records.
`tasks.filter(t => t.status != none and t.status.name == "wip").len()` counts
matches, and `.any`, `.all` and `.map` read the set too. A count is a number
and appears in a comparison, as in a #link(u("/rules/"))[work-in-progress cap].
`tasks` works in `mt ls`, `mt rm`, views, `[[tasks.rules]]`, `[[on.flip]]` and
`[[on.rm]]`. A `required` filter sees one task and refuses `tasks` at config
load.

`topo` is a task's dependency-graph level. A task with no dependency in the
loaded set is level 0, and every other task is one level above its deepest
dependency. `topo` ignores status. Ascending `topo` puts every task after what
it depends on, and unrelated tasks share a level.

`blocks` counts the open tasks that wait on this one, directly or through other
tasks. A collector scores each task alone. A cheap decision that five tasks
wait on can still score low. `blocks` shows what finishing it unblocks, and
falls as work closes.

A dependency is a `depends-on` edge, or an edge of a
#link(u("/links/"))[custom kind] marked `blocking = true`. `ready`, `blocked`,
`topo` and `blocks` read them. An edge to a task outside the loaded set counts
as unmet for `blocked`, and `topo` and `blocks` ignore it. `mt check` refuses
cycles, and neither rank loops on one.

#commands("filters-graph")

= Time and staleness

`now()` reads the pinned local instant, and `date(now())` its day.
`datetime.today()` reads the same day. `ago("N unit")` subtracts a duration:
`"3 hours"` returns an instant, and `"1 day"` or `"1 week"` returns midnight
of that earlier day. Typst dates compare with dates, as in
`x-due != none and x-due <= date(now())`,
`start == none or start <= datetime.today()` and
`date(modified) == status.date`.

`stale()` is a filter prelude word, not a Typst builtin, because the filter
fixes one policy. It takes a whole number of days, compares the pinned day
against `reviewed`, falls back to `status.date`, and treats a missing date as
stale. It tests dates only, so terminal tasks match too. Typst supplies the
date comparisons. `stale(7)` matches tasks more than seven days past their
latest review or status date; the capture adds `and not terminal`:

#terminal("filters-stale")

= Changed files

`changed("states", "glob", ...)` counts the distinct paths git reports changed.
It appears in a comparison, such as
`changed("staged+worktree", "@source") <= count_paths(derived.changes, "@source")`.
#link(u("/split-oversized-tasks/"))[Split oversized tasks] shows that rule, and
#link(u("/estimates/"))[Estimates] compares the same count with a filed
estimate. A rename counts once at its new path. A glob written `"@name"` stands
for the entries of `[dicts.name]`, which must declare `case = "exact"`. A rule
and a commit rule can share one path list.

`changed()` is not a Typst function because Typst cannot read git's working
tree or index. `mt` reads git status once per command and computes the count
from the literal arguments. Every argument is a positional quoted string, and a
computed argument fails with a message showing the literal form.

#table(
  columns: 2,
  table.header([State], [Counts a path that]),
  [`staged`], [differs in the index from `HEAD`.],
  [`worktree`],
  [differs in the working tree from the index, or git doesn't track it.],

  [`staged+worktree`], [is in either. A path in both counts once.],
)

Globs match paths from the repository root, and `**` crosses folders. With no
glob, every path counts. A glob starting with `!` excludes paths another glob
admits.

`count_paths(derived.changes, "@source")` counts distinct, normalized paths a
`{ type = "array", items = "path" }` field holds inside the path sets. It takes
a field name and quoted sets. `mt` counts each task's derived paths, and a
missing field counts zero.

= Commits that touched a file

`touches("path")` matches the tasks named in the
#link(u("/commit-rules/"))[`[commits] trailer`] of any commit that changed the
path. The path is relative to the repository root:

#terminal("filters-touches")

A trailer refers to a task by #link(u("/concepts/#identity"))[stem]
(`Refs: parser`) or path (`Refs: tasks/parser.typ`). A renamed task matches its
old stem through git's renames. A stem outside the loaded set belongs to a
retired task. It matches nothing, and `mt ls --json` lists it under `retired`.
A ref that only matches #link(u("/commit-rules/#the-trailer"))[`[commits]
external-refs`] identifies no task, and `touches()` ignores it.

`touches()` is not a Typst function because Typst cannot read git history or
commit trailers. It takes one positional quoted path, and `mt` answers from the
history index for that path.

The first `touches()` in a command asks git for the repository prefix and
`HEAD`, then reads `.mindtape/cache/` when it matches. On a cache miss it runs
one `git log` and writes the index. `HEAD` or a changed trailer key invalidates
the cache, and later calls reuse it. A command whose filters call neither
`changed()` nor `touches()` runs no git.

`changed()` and `touches()` need a git repository. Outside one, a command-line
filter fails and prints git's reason, and `mt` reports a rule that reads git
once as skipped. Loading a config never runs git. Every git read is read-only
(`--no-optional-locks`).
