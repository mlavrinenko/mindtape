#import "../utils/page.typ": page
#import "../utils/ui.typ": callout
#import "../utils/site.typ": u
#import "../utils/slices.typ": checked-slices, render-slices, slice-block
#import "../utils/config-ref.typ": config-keys-table
#import "../generated/just.typ" as just

#let meta = (
  route: "/hooks/",
  label: "Hooks",
  title: "Hooks",
  summary: "`[[on.flip]]` and `[[on.rm]]` hooks gate or report a write, and `[[on.add]]` hooks fill and file a new task.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

#let schema = json("../generated/config-schema.json")

// The run-less gate is a slice of the `mindtape:flow` pack file.
#let own = checked-slices(
  json("../generated/hooks-config.json"),
  "hooks-config",
  ("stale-gate", "refresh-arms", "on-rm"),
)

`[[on.flip]]` runs actions when `mt flip` changes a task's status, and
`[[on.rm]]` runs them when `mt rm` removes a task. An action prints a message,
lists tasks or runs a command, and a gate can refuse the write.
`[[on.add]]` runs on `mt add`: #link(u("/hooks/add/"))[Add hooks].

= Hook timing

`when` is a #link(u("/filters/"))[filter expression] over the task as it
stands before the write, so `status == "wip"` matches a task leaving `wip`.
`into("name")` matches a flip that stamps the status `name`. An empty `when`
matches every write. `mt` checks each `into()` against the
#link(u("/statuses/"))[status legend] when it loads the config. A removal
stamps no status, so `into()` is a config error in an `[[on.rm]]` `when`.

= Hook names

A hook may have a `name`. Hooks add up across a project, the config layers
above it and the #link(u("/packs/"))[packs] it adopts. A nearer layer can
change a hook that has a name. A later hook with the same `name`
replaces the earlier one at that position, and `disable = ["<name>"]` drops it.
A hook with no `name` always joins the list and nothing replaces it.
`mt config show --origin` labels a named hook `on.flip.<name>`,
`on.rm.<name>` or `on.add.<name>`, and the others `on.flip[<index>]`,
`on.rm[<index>]` or `on.add[<index>]`.
#link(u("/cli/config/"))[`mt config show --resolved`] lists the flip, rm and add
hooks in effect. Two flip hooks in one file can't share a name, and neither can
two rm hooks or two add hooks.

= Actions

`actions` is a list, and each action sets one kind:

#table(
  columns: 2,
  table.header([Action], [Effect]),
  [`{ show = "text" }`], [Prints the text.],
  [`{ list = "filter", title = "..." }`],
  [Prints the matching tasks as a table under `title`. A bare `@view` also applies that #link(u("/named-sets/#views"))[view]'s sort.],

  [`{ run = "command" }`],
  [Runs the command. If it fails, `mt` prints its output and a warning, and the write goes ahead.],

  [`{ run = "command", gate = true }`],
  [Runs the command. A non-zero exit refuses the write.],

  [`{ run = ["cargo", "test"] }`],
  [Runs the program with those arguments and no shell. It takes `gate` and `message` like a string `run`.],

  [`{ gate = true }`], [Refuses every write the hook's `when` matches.],
)

`message` replaces the advice `mt` prints when a gate refuses or a command
fails. `title` goes with `list`, and `gate` and `message` go with `run`.
Actions run in the order written. A gate that refuses stops the actions after
it, and the task file stays untouched.

When a command fails, `mt` adds a line saying what happened to the write. A
gate that fails refuses the write, and the refusal prints the command it ran
and the exit code.

`show`, `list` and the output of a passing command print only when stdout is a
terminal and `--quiet` isn't set. A scripted flip then prints only the flip. A
failing command prints its output either way. `mt rm` has no `--quiet`, and its
hooks print only to a terminal.

= Gates

A gate with no `run` refuses whenever `when` matches, so `when` decides on its
own. The `mindtape:flow` pack refuses to start a task that no one has
reviewed or moved in 30 days, the default of its `days` parameter:

#raw(
  render-slices(
    own,
    (("stale-gate", "refuse to start a task untouched for 30 days"),),
    comment: "#",
  ),
  lang: "toml",
  block: true,
)

`--force` takes a flip past a failing gate, with or without `run`, and
records that in the status note: the command, or the `message` of a gate with
no `run`. So the task file shows which check `mt` skipped. `mt rm` has no
`--force`.

A `run` command, gate or not, runs from the project root with these
variables set:

#table(
  columns: 2,
  table.header([Variable], [Value]),
  [`MINDTAPE_TASK_FILE`],
  [The absolute path of the task file. Unset for an `after` action, which runs for a batch.],

  [`MINDTAPE_TASK_STEM`],
  [The task's `id` is its file stem, unless `id:` sets one. Unset for an `after` action.],

  [`MINDTAPE_TASK_STATUS`],
  [The status `mt` is stamping. A removal stamps none, so it is unset.],

  [`MINDTAPE_FLIP_TASKS`],
  [The tasks an `after` action runs for, one id per line, in the order they landed. A pre-write action sets none.],

  [`MINDTAPE_FLIP_CHAIN`],
  [The flips in progress, this one last, one per line. `mt` reads it, so leave it be. A removal sets none.],
)

An array doesn't get a shell, so `$MINDTAPE_TASK_FILE` in one of its items stays
as written. The program reads the variable itself.

= After the write

`actions` run before the write, so a gate can still refuse it. `after` holds
actions that run once the batch's writes have landed, after `mt` revalidates
what it wrote. They cannot refuse anything, so `gate` is a config error there.
A command that exits non-zero prints its output and a warning, and the flip
still exits zero. `message` replaces that warning's advice.

That is the phase a project refreshes what its own write staled. This repo
flips a task with `mt wip` or `mt done`, and either write stales the two
untagged #just.check() arms that read `truth/tasks/**`. The hook below
refreshes them. It has no `when`, and every flip runs it:

#raw(
  render-slices(
    own,
    (("refresh-arms", "refresh the arms the flip staled"),),
    comment: "#",
  ),
  lang: "toml",
  block: true,
)

An `after` action runs once for the batch, not once per task, so a two-target
`mt flip` runs it once. It sees the batch, not one task: `MINDTAPE_TASK_FILE`
and `MINDTAPE_TASK_STEM` are unset, and `MINDTAPE_FLIP_TASKS` lists the landed
tasks instead. A `run` waits for `mt allow` like every other one.

= A hook that flips a task

A command may run `mt flip` itself, say to close a parent once its last child
finishes. That nested flip runs the other task's own hooks and gates too. It
cannot flip a task into a status already in progress above it. A `done` gate
that runs `mt done` on its own task would fire itself, so `mt` refuses the inner
flip, names every flip in the chain, and exits 1. Two hooks that close each
other end the same way, on the second visit to the first task, and `--force`
doesn't lift the refusal on the inner one. A chain also stops at 16 nested
flips, which catches a hook that keeps adding fresh tasks and flipping them.

= Removal hooks

`[[on.rm]]` runs actions when `mt rm` removes a task. It takes the same `when`
and `actions` as `[[on.flip]]`, and its `when` reads the task as it stands
before the file goes:

#raw(
  render-slices(own, (("on-rm", "a gate on the removal"),), comment: "#"),
  lang: "toml",
  block: true,
)

A gate refuses the whole removal. `mt rm` runs every matching hook before it
writes anything. A refusal then leaves every file where it was. `mt rm --dry-run`
doesn't run a hook. `[rm] default-filter` and
`[rm] strategy` stay the command's own config, not a hook.

= Trust and portability

#callout("warn")[
  A hook's `run` command is as trusted as a `Justfile` recipe or a git hook.
  It comes from the project's config, runs with your permissions and without a
  sandbox, so `mt` runs none until you read the commands and run
  #link(u("/cli/allow/"))[`mt allow`] in the repo.
]

Until then a gate with `run` refuses the write and names `mt allow`, and
`--force` takes a flip past it. `mt` skips a `run` without `gate`, and an
`after` `run`, and warns once with the commands it did not run. A gate with no
`run` doesn't need approval.

The two shells don't share syntax, so a project used on both writes the command
as an array, such as `run = ["cargo", "test"]`. `mt` starts the program itself
and passes each item as one argument on every platform. The program must be one
the platform can start, not a shell script on Windows. `mt allow` lists an
array as written, and turning a string into an array, or back, asks again.

A flip hook runs only when `mt flip` or a status command such as `mt done`
changes a status, an rm hook only when `mt rm` removes a task, and an add hook
only on `mt add`. `mt check`, `mt ls` and the other read commands run none of
them. A hook is a config error when its `when` doesn't parse, its `into()`
doesn't give a known status, or its action doesn't set a kind. Every command
then fails until you fix it.
