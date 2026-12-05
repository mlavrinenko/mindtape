#import "../utils/page.typ": page
#import "../utils/ui.typ": terminal
#import "../utils/site.typ": u
#import "../utils/slices.typ": checked-slices, render-slices

#let meta = (
  route: "/commit-rules/",
  label: "Commit rules",
  title: "Commit rules",
  summary: "How `mt check --commit-msg` checks a commit's `Refs` trailer and message against the project's commit rules.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

`mt check --commit-msg <file>` checks the commit you're writing against the
project's `[commits]` config. Run it from a `commit-msg` hook and git refuses a commit that breaks a
rule. `mt check --commits <range>` runs the same checks over commits already
made. #link(u("/trace-commits-to-tasks/"))[Trace commits to tasks]
walks through the setup, from a refused commit to `touches()`.

The examples run in a git copy of `examples/rules/`, whose config has the
three commit rules below. #link(u("/packs/"))[Packs] lists the rules each pack
holds. A rule that reads a task, rather than the commit, is
#link(u("/commit-rules/scope/"))[Task and tip scope].

#let parts = (
  ("trailer", "the trailer that names tasks"),
  ("commit-scope", "a rule that runs once per commit"),
)

#let slices = checked-slices(
  json("../generated/commit-rules-config.json"),
  "commit-rules-config",
  ("trailer", "commit-scope", "task-scope", "tip-scope", "run"),
)

#raw(render-slices(slices, parts, comment: "#"), lang: "toml", block: true)

= The hook

The hook is one line. Git passes the message file as its first argument:

#terminal("commit-hook")

`mt check` skips a merge commit. The merge joins commits that each went
through a check on its own, so `mt check` does not judge the merged branch as
one commit. Pass `--check-merges` to check one anyway.

Outside a git repository, `mt check --commit-msg` fails with
`not a git repository`.

= The trailer

`[commits] trailer`, `Refs` by default, sets the trailer whose values are
task stems, one #link(u("/concepts/#identity"))[stem] per line. A line may list
more than one ref, split on commas or whitespace, and the trailer may repeat.
Whatever the rules say, `mt` refuses a value that doesn't point at a task and
matches no external pattern. `mt` refuses a path that points at a task too,
and asks for its stem. A path changes when a task moves to another folder, and a
stem stays unique in the project:

#terminal("commit-refs-path")

A repo that tracks work elsewhere keeps `Refs:` as its one trailer.
`[commits] external-refs` lists regexes. `mt` treats a ref that points at a
task as a task ref. It treats one that matches a pattern as an external ref,
kept opaque. It refuses the rest. The config above accepts `r#45782`. A ref with a comma or a
space goes in double quotes, as in `Refs: "redesign one"`, or escapes that
one character with a backslash. `touches()` and a `scope = "task"` rule ignore
external refs.

= The message command

`[commits] run` names a command that checks every commit message.
`mt check --commit-msg` and `mt check --commits` run it once per message, from
the project root, with the message on stdin. A non-zero exit fails the check,
and `mt` reports each line the command prints as one problem. The command is
the project's, not `mt`'s: this repo points it at a Vale script, and another
project can point it at its own checker.

#raw(
  render-slices(
    slices,
    (("run", "the command every commit message goes through"),),
    comment: "#",
  ),
  lang: "toml",
  block: true,
)

The `commit-msg` hook runs it through `mt check --commit-msg`, so a bad message
never becomes a commit. A merge commit passes, as every commit check skips one.

= Commit rules

`[[commits.rules]]` takes the same keys as `[[tasks.rules]]`: `name`, `when`,
`assert`, `message` and `severity`. `scope = "commit"`, the default, runs the
rule once per commit, over these fields:

#table(
  columns: 2,
  table.header([Field], [Holds]),
  [`subject`], [The message's first line.],
  [`refs`],
  [The trailer's `refs` holds task stems and external refs as written. A line
    may list more than one, split on commas or whitespace.],

  [`trailers`],
  [Every trailer line of the message, whatever its key, as `Key: value`.
    `matches(trailers, "^Changelog: none$")` finds one.],

  [`files`],
  [Every staged path, relative to the repository's top level. A rename gives
    both its paths. Under `git commit --amend` the paths are diffed against
    the parent of the commit being replaced, so an amend that adds a task's
    flip to its work commit still sees the work.],

  [`tasks_only`],
  [Whether the commit stages at least one file and every staged file is a
    task file: a regular `.typ` file under a `[tasks] roots` entry, outside
    every reserved `.mindtape`/`.git` component and template dir. It is
    decided by path, so a markerless `.typ` counts, a tracked-deleted path
    counts, and a symlink does not.],

  [`in_range`],
  [Whether the commit is read from a range: true under
    `mt check --commits`, false under `mt check --commit-msg`.],

  [`is_merge`],
  [Whether the commit has more than one parent. A merge is skipped unless
    `--check-merges` asks for it.],
)

Commit classification reads the state's own config and task files: the index
for `mt check --commit-msg`, and each commit's tree for
`mt check --commits`. A path is a task file when
#link(u("/concepts/#which-files-count-as-tasks"))[Which files count as tasks]
admits it under that state's `[[tasks.roots]]` and `[templates] dirs`.

The operators come from the #link(u("/filters/"))[filter language]. The
functions are `has(field)`, `miss(field)` and `matches(field, "regex")`. Over a
list, `matches` is true if any entry matches, so
`!matches(files, "^services/")` means the commit changes nothing under
`services/`.

`count(files, "glob"…)` is a number: how many of the commit's files the globs
admit, with the same `"!glob"` excludes as `changed()`. It sits on the left of
a comparison, so `count(files, "!docs/**") <= 1` caps the commit at one file
outside `docs/`. A rename counts once, as in `changed()`, while `has` and
`matches` still see both of its paths. `"@name"` reads a `[dicts.name]` path
set the same way `changed()` does. `subject` also compares with a string.

If a commit-scope rule reads a task field, `mt` refuses it when it loads the
config, and lists the fields a commit rule can read.

A breach names the message file and the rule. Here a migration has no
`Refs:` trailer, and then the same commit names its task:

#terminal("commit-scope-breach")

`subject` is also how a rule exempts a commit autosquash will drop. The
`mindtape:tasks` pack's `name-task-in-refs-trailer` adds
`!matches(subject, "^(fixup|squash|amend)! ")` to its `when`, so a
`git commit --fixup` needs no `Refs:`. The pack's `squash-every-autosquash-commit` is
the other half. It reads `in_range`, so the hook lets a fixup through and
`mt check --commits` refuses one that was not squashed.

Rules merge by `name` across #link(u("/config/#layers"))[config layers] and
#link(u("/packs/"))[rule packs], like `[[tasks.rules]]`. To replace a
pack's rule, declare one with its name. To drop it, use `disable`.

