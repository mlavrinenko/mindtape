# Filter language

Reference for the mindtape skill. Read this when you write a filter for
`mt ls`, `mt rm`, a view or a config rule. Try a filter with `mt ls` before you
save it in config, because `mt ls` shows what it selects.

## In a listing

With no filter, `mt ls` applies the first `[[ls.rules]]` entry whose condition
holds; if none matches, it applies the project's default view. The line under
the table leads with the rows shown, then says which one ran and the filter it
applied, as in
`3 of 12 tasks · default view (!terminal && (miss(start) || start <= now()))`,
or the view's `description` when it has one. A filter argument replaces only the
filter; that rule's or view's sort and columns still apply. `-n N` keeps the
first N rows after the sort, and `mt ls @view` uses one of the views that
`mt config show --resolved` prints.

## Fields

- `status`, `x-kind`, `x-assignee`, `title` and `id` are strings. A `status`
  value the legend does not declare is an error, with the nearest status named.
- A declared numeric field such as `x-difficulty` is a number. A collector's
  score such as `derived.priority` is a number too, and compares as the value
  the formula returns.
- `start`, `reviewed` and `status.date` are ISO dates. `now()` on the right
  side is the current instant, and a date field reads its date, so
  `start < now()` is today. A declared date field such as `x-due` compares the
  same way, and a declared `format = "date-time"` field compares as an
  instant: `x-reviewed.at < now()` holds for a review at 08:00 today.
- `modified` is the task file's mtime as a local timestamp,
  `YYYY-MM-DDTHH:MM:SS`, compared as a date. `modified >= now()` is today, and
  `modified >= ago("1 day") && modified < now()` is yesterday. `ago("...")`
  reads a calendar interval (`"1 month"`) as a date and a clock interval
  (`"3 hours"`) as a timestamp. `date(modified)` is its date part, so
  `date(modified) == status.date` matches a task closed on the day its file
  changed.
- `status.name` is the same value as `status`. `status.date`, `status.note`
  and `status.index` are the status date, note and 0-based legend position;
  the bare prelude bindings `status_date`, `status_note` and `status_index`
  read the same parts. `tasks` is the whole loaded set as an array.
- `path` is the task file's path from the project root, with `/` separators.
  `dir` is its folder part, empty in a root itself. `file` is a column only,
  and a filter on it is an error.
- `depth` is the folder depth under the root, 0 for a task in the root itself.
- `topo` is 0 for a task with no blocking dependency in the loaded set, else
  one more than its deepest dependency. Ascending `topo` is a valid working
  order.
- `blocks` counts the unfinished tasks that wait on this one, directly or
  through other tasks.
- `children` counts the task's `parent`-edge children. `progress` is the
  finished share of them, from 0 to 1, and a task with no children has no
  `progress` value.
- A field whose `enum` references a dictionary reads one item property through
  a dotted name. `x-assignee.kind == "human"` compares a scalar, and
  `has(x-assignee.roles, "maintainer")` tests a list property. A list property
  never equals a literal, and a list field reads each item, so
  `has(x-reviewers.roles, "maintainer")` matches when any item holds the role.
  An unknown property fails the config load and lists the dictionary's
  properties.
- `estimate.<unit>` is one unit of the `estimate` dict, as a number.
- `estimate` takes `has()` and `miss()` only: `has(estimate, "days")`.
- `tags` is the written and derived tags as a list of text: `has(tags, "frontend")`,
  `len(tags)` and `--sort tags`.
- `links` is the task's edges as a list of records, each carrying `task`, `kind`
  and `note`. `len(links)` counts them and `has(links)` tests that there are
  any. No expression reads one field of an edge yet, and a text call, a
  comparison and `has(links, …)` all refuse it. A kind stays
  `has_link("kind")`.
- `derived.<name>` is a field a `[[tasks.collectors]]` entry computes. A
  scalar compares and sorts; a list or record does not. `derived.<name>.<field>`
  reads one record field.
- An `x-<ns>` slot reads only while `[tasks.fields]` declares it. Text, a
  number or a boolean compares like any field: `x-machine == "alpha"`, and the
  declared `type` decides which of the three it reads as. A boolean is `true` or
  `false` and orders false before true. A list never equals a
  literal, so `has(x-machine, "alpha")` tests membership, and it sorts by its
  joined text. A dict such as `x-goals` or `x-priority` takes `has()` and
  `miss()` only. A dotted name reads a leaf of a declared record, as in
  `x-goals.product.effect` or `x-priority.impact`. An undeclared name in a
  saved filter fails the config load, with the `[tasks.fields]` entry to add;
  an ad-hoc filter refuses it the same way.

A name keeps its hyphens, as in the task file: `x-goals`,
`estimate.src-files`.

A field the task lacks never equals a literal, so
`x-kind != "bug"` matches a task with no `x-kind`. Use `miss(x-kind)` to match tasks
that lack the field.

`--sort` takes every field above except `estimate.<unit>`, `estimate`, `links`
and a list or record `derived.<name>`. A list of text sorts by its joined text,
`tags` included. A declared record root has no order, so `--sort x-goals` draws
a leaf to name instead, as `--columns` does. A list of records has no order
either, so `--sort links` says so. It also takes `ready`, which sorts ready
tasks before blocked ones and finished ones last. Bare `status` sorts by legend
position.

## Operators

`==`, `!=`, `<`, `>`, `<=`, `>=`, `&&`, `||`, `!` and parentheses.

## Predicates

- `ready` matches an open task whose `depends-on` targets are all finished and
  whose `waits-on` checkers all exit 0. `blocked` matches an open task with an
  unfinished target, or with a checker that exits anything else. A link kind
  the config marks `blocking` counts as `depends-on` does.
- `terminal` matches a task whose status the legend marks terminal.
- `has(f)` and `miss(f)` test whether the task has field `f`.
  `has(f, "v")` matches when `f`'s list holds `v`, its scalar equals `v`, or
  its dict has the key `v`.
- `exists` matches inside `head(...)`, `staged(...)` or `worktree(...)` of a
  task-scope commit rule when that state holds the task's file. Any other
  filter refuses it.
- `has_tag("t")` matches an authored or folder-derived tag.
- `has_link("kind")` matches a task with at least one edge of that kind.
- `contains("s")` is a case-insensitive substring search over `title`, `id`
  and the body, or over the fields in `[ls] contains-fields` when the project
  sets it. `contains("s", f, …)` searches the named fields: any field above,
  `body`, `note` (the link notes) or `tags`.
- `starts_with("s", f)` matches when field `f` starts with `s`, ignoring
  case. It takes exactly one field, which may be any field `contains()`
  searches, including `body`, `note` and `tags`. There is no default haystack.
- `old("f")` reads field `f` from the task before any `[[on.add]]` hook ran.
  It reads as a value, so `matches(old("title"), …)` works. It refuses every
  field the draft cannot answer, such as `id`, `path`, `dir`, `file` and
  `derived.<name>`. Only an add hook's `when` accepts it.
  `template == "name"`, `template != "name"` and `from_template("name")` test
  the template `mt add` used, also only in an add hook.
- `stale(N)` matches a task whose `reviewed` date, or else status date, is
  more than N days old. A task with neither date is stale too.
- `in_view("v")`, written `@v` for short, matches when view `v`'s filter does.
- `matches(f, "re")` matches when the text of field `f`, which may be `body`,
  `note` or `tags`, matches the unanchored regular expression. `f` may also be
  `word(...)` or an add hook's `old(...)`.
- `in_dict("d", s)` matches when string `s` is in dictionary `d`, a
  `[dicts.d]` section or a built-in. `word(f, n)` gives the n-th word of a
  string field, counting from 1, and works only as an argument here or in
  `matches`: `in_dict("verbs", word(title, 1))`. The `verbs` dictionary comes
  from the `mindtape:tasks` pack. Without the pack, use the built-in
  `mindtape-verbs` or declare `[dicts.verbs]`. `mt dicts d` lists the values
  of `d`.
- `len(f)` counts the items of a list field, and a missing field counts 0.
- `touches("path")` matches the tasks named in the `Refs:` trailers of commits
  that changed that file. `[commits] trailer` sets the trailer key. Run
  `mt ls 'touches("<path>")'` before you edit a file.

## Counts

A count is a number, so it goes in a comparison.

- `count(expr)` counts the loaded tasks that match `expr`, whatever the rest
  of the filter selects: `count(status == "wip") <= 1`.
- `count_paths(f, "@set", "!glob", …)` counts distinct, normalized paths a
  `{ type = "array", items = "path" }` derived field holds inside the path
  sets.
- `changed("states", "glob", "!glob", …)` counts the paths git reports
  changed. The states are `staged`, `worktree` or `staged+worktree`. Globs are
  relative to the repository root, and a `!` glob excludes:
  `changed("staged+worktree", "@source") <= count_paths(derived.changes, "@source")`.
  A rename counts once, at its new path. A glob written `"@name"` stands for
  the values of the `[dicts.name]` set, which declares `case = "exact"`.

## In config only

`into("s")` matches when a flip stamps status `s`. It works in an
`[[on.flip]]` `when` expression and in a `scope = "task"` commit rule.

`into_terminal()` matches when a flip stamps any status the legend marks
`terminal = true`. It works in an `[[on.flip]]` `when` expression, and a
legend with no terminal status refuses it. A removal stamps no status, so an
`[[on.rm]]` `when` refuses it too.
