# Filter language

Write filters for `mt ls`, `mt rm`, a view or a config rule in Typst. Try a
filter with `mt ls` before saving it in config, because `mt ls` shows what it
selects.

## In a listing

With no filter, `mt ls` applies the first `[[ls.rules]]` entry whose condition
holds, else the project's default view. The line under the table leads with
the rows shown, then says which one ran and the filter it applied, as in
`3 of 12 tasks · default view (not terminal and (start == none or start <= date(now())))`,
or the view's `description` when it has one. A filter argument replaces only
the filter, so that rule's or view's sort and columns still apply. `-n N`
keeps the first N rows after the sort, and `mt ls @view` uses one view printed
by `mt config show --resolved`.

`mt find TERM…` expands each term to `lower(field).contains("term")` arms over
`[ls] contains-fields` joined with `or`, and joins terms with `and`. With no
`[ls] contains-fields`, the haystack is `title`, `id` and `body`. To search
one field, write the filter: `mt ls 'lower(title).contains("bug")'`.

## Fields

Every field is a bare Typst name: `status`, `title`, `id`, `start`, `reviewed`,
`modified`, `path`, `dir`, `depth`, `topo`, `blocks`, `children`, `progress`,
`tags`, `links`, `estimate`, `body`, `note`, `derived`, `terminal`,
`status_date`, `status_note` and `status_index`. `task` is the current task
record: it carries the `status` dict, task fields, collections, `estimate`,
`body`, `note`, `derived`, declared `x-` roots and `terminal`. It omits the
bare `status_*` aliases, `tasks`, `ready`, `blocked` and `exists`. `tasks` is
the loaded set as an array of task records.

- `status` is a dict, or `none` without a status stamp. Read `status.name`,
  `status.date`, `status.note` and `status.index`. `status.name == "wip"`
  compares the lifecycle name, while `status == "wip"` compares the dict and
  is false. `status_date`, `status_note` and `status_index` bind the same
  three parts. An undeclared status name fails, with the nearest suggested.
- A declared numeric field such as `x-difficulty` is a number, and a
  collector's score such as `derived.priority` compares as its formula's
  value. A declared boolean reads `true` or `false` and orders false first.
- `start`, `reviewed`, `status.date` and a declared date such as `x-due` hold
  a day, a `datetime` without a time. Compare them with another date value:
  `x-due != none and x-due <= date(now())`,
  `start == none or start <= datetime.today()`,
  `datetime(year: 2026, month: 10, day: 1)` or `status.date`. A date field
  does not order against `now()`, which carries a time.
- `modified` is the task file's local modification timestamp, or `none`. It
  compares as an instant with `now()` and clock-unit `ago()`, as in
  `modified >= ago("3 hours")`. `date(modified)` reads its day, so
  `date(modified) == status.date` matches a file changed the day status
  records.
- `now()` is the current local instant, `date(now())` its day and
  `datetime.today()` the same pinned day. `ago("N unit")` subtracts a duration
  from the pinned clock: seconds, minutes, hours, days or weeks. A clock unit
  such as `"3 hours"` returns an instant, a calendar unit such as `"1 day"`
  or `"1 week"` returns midnight of that earlier day. `MINDTAPE_NOW` pins it.
- `stale(N)` takes a whole number of days and matches a task whose `reviewed`,
  else `status.date`, is over N days before the pinned day; neither date is
  stale. It tests dates only, so terminal tasks match too. A non-integer fails.
- `path` is the task file's path from the project root, with `/` separators.
  `dir` is its folder part, empty in a root itself. `file` is a column only,
  and a filter on it is an error. `depth` counts folders under the root, 0 in
  the root itself.
- `topo` is 0 with no blocking dependency in the loaded set, else one more
  than its deepest; ascending `topo` is a valid working order. `blocks` counts
  the unfinished tasks waiting on this one, directly or through others.
- `children` counts `parent`-edge children, and `progress` is their finished
  share from 0 to 1, `none` with no children. `body` is the prose after the
  `task.with(...)` marker, and `note` joins the link notes as one text.
- `tags` is the written and derived tags as an array of text: `"frontend" in
  tags`, `tags.len()`, `tags.contains("front")`, and `--sort tags`.
- `links` is an array of edge dicts with `task`, `kind` and `note`:
  `links.len()`, `links.any(l => l.kind == "depends-on")` and
  `links.filter(l => l.kind == "related")`. `--sort links` fails because the
  list holds records.
- `estimate` is a dict of unit to quantity, empty when none. Read a unit with
  `estimate.at("files", default: 0)` or `estimate.at("files", default: none)`,
  test it with `"files" in estimate`, and count units with `estimate.len()`.
  `[tasks.estimate] units` lists the units a task may carry.
- `derived` is a dict of collector values. `derived.<name>` reads one: a
  scalar compares and sorts, a list or record does not. Read a list's length
  with `.len()`, its paths with `count_paths(derived.changes, "@source")`, a
  dict key with `derived.<name> != none and "key" in derived.<name>`, and a
  record field as `derived.<name>.<field>`. A collector whose `when` excluded
  the task reads `none`.
- A field such as `x-assignee` whose `enum` references a dictionary reads one
  item property through a dotted name. `x-assignee.kind == "human"` compares a
  scalar, and `x-assignee != none and "maintainer" in x-assignee.roles` tests
  a list property, which never equals a literal. A list field reads every
  item's property, so `x-reviewers != none and "maintainer" in
  x-reviewers.roles` matches when any item holds the role. An unknown property
  fails config load and lists the dictionary's.
- An `x-<ns>` field reads only while `[tasks.fields]` declares it. Its type
  decides the value: text, number, boolean, list or dict. A list tests
  membership with `in`, as in `x-machine != none and "alpha" in x-machine`,
  and never equals a scalar. A dict tests keys with `in`, as in
  `x-goals != none and "product" in x-goals`. Declared records such as
  `x-goals` and `x-priority` read a leaf with a dotted name, as in
  `x-goals.product.effect` or `x-priority.impact`. An undeclared name fails
  config load with the `[tasks.fields]` entry to add, and an ad-hoc filter
  refuses it. `x-kind != "bug"` matches a task with no `x-kind`, and
  `x-kind == none` selects tasks without it.
- `terminal` matches a task whose status the legend marks terminal. The same
  boolean is `task.terminal`, and `tasks.filter(t => t.terminal)` reads it on
  each loaded task. `ready` and `blocked` are bare values, not record keys.

## Operators

Use Typst operators: `==`, `!=`, `<`, `>`, `<=`, `>=`, `and`, `or`, `not`,
`in` and parentheses. `and` binds before `or`, and `not` binds before `and`.

- An absent optional scalar, `status`, unset `x-` field or excluded
  `derived.<name>` reads `none`. `tags` and `links` are empty arrays,
  `estimate` an empty dict, and `body` and `note` text, empty when unset.
  `x-kind == "bug"` matches no task without `x-kind`, while `x-kind != "bug"`
  matches it, and `x-kind == none` selects tasks without the field.
- An ordering comparison against `none` fails. Guard it with
  `x-kind != none and x-kind < "bug"`.
- `not (field <= 2)` differs from `field > 2` when the field may be missing.
  Use the guard or a default: `not (estimate.at("files", default: none) !=
  none and estimate.at("files", default: none) <= 2)`.
- `in` tests membership in an array or a dictionary key, and substring in
  text. A list field never equals a scalar: use `x-machine != none and
  "alpha" in x-machine`. On text, `"au" in title` tests a substring.

## Words and functions

- `ready` matches an open task whose blocking dependencies are terminal and
  whose `waits-on` checkers all pass. `blocked` matches an open task with an
  unfinished or missing dependency, or a checker that still waits or can't
  tell. A link kind the config marks `blocking` counts as `depends-on` does.
- `exists` matches inside `head(...)`, `staged(...)` or `worktree(...)` of a
  task-scope commit rule when that state holds the task's file. Any other
  filter refuses it.
- `in_view("v")`, written `@v` for short, matches when view `v`'s filter does.
  `@v` inside a larger expression is just the view's filter.
- `old("f")` reads field `f` from the task before any `[[on.add]]` hook ran:
  `old("x-kind") == "feat"`, `old("title").contains(regex("^Add"))`.
  `old("status")` reads the status name and `old("tags")` the tags joined as
  text. It refuses fields the draft cannot answer (`id`, `path`, `dir`, `file`,
  `derived.<name>`) and works only in an add hook's `when`. `template ==
  "name"`, `template != "name"` and `from_template("name")` test the template
  `mt add` used, also only in an add hook.
- `date(value)` reads the day part of a date or timestamp value, or `none`
  for `none`. Compare it with `datetime(year: 2026, month: 12, day: 31)`,
  `date(now())` or `status.date`. A value that is neither is an error.
- `changed("states", "glob", "!glob", ...)` counts the paths git reports
  changed. States are `staged`, `worktree` or `staged+worktree`. Globs are
  relative to the repository root, a `!` glob excludes, and a rename counts
  once at its new path; no glob counts every path. A glob `"@name"` stands for
  the values of `[dicts.name]`, which declares `case = "exact"`, and arguments
  are positional quoted strings. `mt` reads git status once per command and
  computes the count; outside git a command-line filter fails and a rule
  reports once as skipped. Loading a config never reads git.
- `count_paths(f, "@set", "!glob", ...)` counts distinct normalized paths in
  a `{ type = "array", items = "path" }` derived field inside the path sets,
  from positional literals. `mt` counts each task's paths; a missing field is 0.
- `touches("path")` matches tasks named in the `Refs:` trailers of commits
  that changed that file; `[commits] trailer` sets the key. A trailer names a
  task by stem or path, a renamed task matches its old stem, a retired stem
  matches nothing, and an external ref identifies no task. The first call asks
  git for the repository prefix and `HEAD`, then reads the index from
  `.mindtape/cache/` or runs one `git log` on a miss; later calls reuse it, and
  `HEAD` or a changed key invalidates it. A command calling neither `changed()`
  nor `touches()` runs no git, and every git read uses `--no-optional-locks`.
  Run `mt ls 'touches("<path>")'` before editing a file.
- `tasks.filter(t => ...).len()` counts loaded tasks. `tasks` works in
  `mt ls`, `mt rm`, views, `[[tasks.rules]]`, `[[on.flip]]` and `[[on.rm]]`;
  a `required` filter sees one task, and `mt` refuses a `tasks` query there.

## In config only

`into("s")` matches when a flip stamps status `s`, in an `[[on.flip]]` `when`
expression or a `scope = "task"` commit rule.

`into_terminal()` matches when a flip stamps a status the legend marks
`terminal = true`, in an `[[on.flip]]` `when` expression. A legend with no
terminal status refuses it. A removal stamps no status, so `[[on.rm]]` does.

## Sorting and loading

`--sort` takes `field`, `field:asc` or `field:desc`, and repeats for tie
breaks. It accepts `status`, `status.name`, `status.date`, `status.note`,
`status.index`, `title`, `id`, `start`, `reviewed`, `modified`, `path`, `dir`,
`depth`, `topo`, `blocks`, `children`, `progress`, `tags` and `ready`, a scalar
`derived.<name>`, and a declared `x-<ns>` leaf whose type is scalar or a list.
It rejects `x-goals`, `x-priority`, `estimate`, `links`, `body`, `note`,
`terminal`, the `status_*` aliases, `tasks` and `exists`. A list sorts by its
joined text. A record root has no order, and a scalar or list leaf sorts: a
closed record suggests a leaf (`--sort x-priority` suggests
`x-priority.confidence`), while an open record such as `x-goals` has none.
`--sort links` fails because it holds records, and `--sort estimate` is an
unknown field. `ready` sorts ready, blocked, then terminal last; `status`
sorts by legend position and `status.name` alphabetically. Any other direction
fails. `[ls] default-sort` takes the same specs.

`mt` compiles every saved filter when it loads the config, so a view or rule
with a bad expression fails by name before any listing. A status name outside
the legend fails a saved filter with the nearest suggestion.
