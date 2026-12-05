#import "../../utils/page.typ": page
#import "../../utils/ui.typ": callout, commands, exit-code, terminal
#import "../../utils/site.typ": u

#let meta = (
  route: "/filters/functions/",
  label: "Functions in depth",
  title: "Functions in depth",
  summary: "The filter functions that read more than a task's own fields: text, the dependency graph and git.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

#link(u("/filters/"))[Filter language] lists every function in one table. These
four read more than the task's own fields, and each gets its own section. The
examples ran in `examples/api-service`.

= Text functions

Three functions read text, and each takes a field, `word(...)` or an add
hook's `old("field")` as its text. `word(value, n)` is the n-th word of a text
value, counting from 1, with punctuation trimmed from both ends, so
`"Fix: the slug"` has `Fix` as its first word. It returns text, so it only
appears as an argument. `matches(value, "regex")` matches a Rust `regex`
pattern anywhere in the text. `in_dict("name", text)` matches when the text
is in the named #link(u("/named-sets/"))[dictionary]. Like `contains()`,
`matches()` and `in_dict()` also read `body`, `note` and `tags`. The last
example then finds a task that still has a template's placeholder line:

#commands("filters-strings")

`api-service` extends the #link(u("/packs/"))[`mindtape:tasks`] pack,
which declares the `verbs` dictionary. Without the pack, use the built-in
`mindtape-verbs`, or declare your own `[dicts.verbs]`.

`word()` splits on whitespace and ignores Typst markup. A title
that opens with a code span, such as #raw("`mt ls` prints paths"), has `mt`
as its first word, so the last example above lets `matches()` accept it.

`matches()` and `in_dict()` don't match a value that isn't there, such as a
missing field or a word past the end of the title. That's how `==` reads one,
so `!matches(...)` does match it. Anything else wrong is an error that states
the problem, such as an unknown dictionary, a pattern `regex` refuses, a
number where text belongs, or a wrong argument count. `mt ls` exits
#exit-code("filters-unknown-dict"):

#terminal("filters-unknown-dict")

`mt` also runs each filter saved in config once when it loads the config, so
a view or rule with a bad expression fails by name before any listing. A
status that no `[[tasks.status]]` entry declares is a bad expression too:
`status == "wpi"` fails and suggests `wip`, rather than returning an empty result.

= Dependencies and counts

`ready` matches an open task whose dependencies are all in a
#link(u("/statuses/#the-default-legend"))[terminal] status. Its
#link(u("/wait-on-upstream/"))[`waits-on` checkers] must all say the wait is over.
`blocked` matches an open task with at least one dependency that isn't,
including a missing one, or with a checker that says it still waits or can't
tell. A task in a terminal status is neither, and `terminal`
matches it. `mt ls` lists ready tasks first.

The `why` column lists what each blocked task waits on:

#terminal("filters-blocked")

`count(expr)` is how many loaded tasks match `expr`. It's a number, so it
appears in a comparison. It counts every loaded task, whatever the rest of
the filter selects, so a rule such as a
#link(u("/rules/"))[work-in-progress cap] can compare it on every task.
`count()` works where `mt` loads the full set: `mt ls`, `mt rm`, views,
`[[tasks.rules]]`, `[[on.flip]]` and `[[on.rm]]`. A `required` filter can't use it, and
`mt` refuses one that does when it loads the config.

`topo` is a task's level in the dependency graph. A task with no dependency
in the loaded set is at level 0, and any other task is one level above its
deepest dependency. `topo` ignores status, so ascending `topo` is an order in
which every task comes after what it depends on. Unrelated tasks share a
level.

`blocks` counts the open tasks that wait on this one, directly or through
other tasks. A priority framework scores each task on its own, so a cheap
decision that five tasks wait on can score low. `blocks` shows what finishing
it unblocks. A finished task doesn't block anything, and `blocks` falls as
work closes.

A dependency is a `depends-on` edge, or an edge of a
#link(u("/links/"))[custom kind] marked `blocking = true`. `ready`, `blocked`,
`topo` and `blocks` all read them. An edge to a task that isn't loaded counts
as unmet for `blocked`, and `topo` and `blocks` ignore it. `mt check` refuses
a dependency cycle, and neither rank loops on one.

#commands("filters-graph")

= Changed files

`changed("states", "glob", ...)` counts the distinct paths git reports
changed, so it appears in a comparison, such as
`changed("staged+worktree", "@source") <= count_paths(derived.changes, "@source")`.
#link(u("/split-oversized-tasks/"))[Split oversized tasks] shows that rule, and
#link(u("/estimates/"))[Estimates] compares the same count with a filed
estimate. A rename counts once, at its new path. A glob written `"@name"` stands for the entries of the
`[dicts.name]` set, which must declare `case = "exact"`, so a rule and a
commit rule can share one path list.

#table(
  columns: 2,
  table.header([State], [Counts a path that]),
  [`staged`], [differs in the index from `HEAD`.],
  [`worktree`],
  [differs in the working tree from the index, or git doesn't track it.],

  [`staged+worktree`], [is in either. A path in both counts once.],
)

Globs match paths from the repository root, and `**` crosses folders. With
no glob, every path counts. A glob starting with `!` excludes paths another
glob admits.

= Commits that touched a file

`touches("path")` matches the tasks named by the
#link(u("/commit-rules/"))[`[commits] trailer`] of any commit that changed the
path. The path is relative to the repository root:

#terminal("filters-touches")

A trailer may refer to a task by #link(u("/concepts/#identity"))[stem]
(`Refs: parser`) or by path (`Refs: tasks/parser.typ`). A task `mt mv` renamed
still matches its old stem, through the renames git records. A stem outside the
loaded set belongs to a retired task. It doesn't match anything, and
`mt ls --json` lists it under `retired`. A ref that only matches
#link(u("/commit-rules/#the-trailer"))[`[commits] external-refs`] identifies no
task, so `touches()` ignores it.

The first `touches()` in a command reads the history with one `git log`. `mt`
caches the result in `.mindtape/cache/` until `HEAD` or the trailer key
changes. A command that skips `touches()` doesn't run git.

`changed()` and `touches()` need a git repository. Outside one, a filter typed
on the command line fails and prints git's reason, and `mt` reports a rule that
reads git once as skipped. Loading a config never runs git. Git runs
read-only (`--no-optional-locks`) and at most once per command.

