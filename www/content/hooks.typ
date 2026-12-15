#import "../utils/page.typ": page
#import "../utils/site.typ": u
#import "../utils/slices.typ": checked-slices, render-slices, slice-block
#import "../utils/config-ref.typ": config-keys-table
#import "../utils/schema-ref.typ": schema-desc
#import "../generated/just.typ" as just

#let meta = (
  route: "/hooks/",
  label: "Hooks",
  title: "Hooks",
  summary: "`[[on.flip]]` and `[[on.rm]]` hooks gate or report a write, and `[[on.add]]` hooks fill a task and run commands after.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

#let schema = json("../generated/config-schema.json")

// The `MINDTAPE_*` variables a `run` command sees, off `HOOK_ENV` in
// crates/mindtape-cli/src/cmd/hook_env.rs, which the three call sites read.
// The table below holds no name by hand.
#let hook-env-rows = json("../generated/hook-env.json").hook_env

// The run-less gate is a slice of the `mindtape:flow` pack file.
#let own = checked-slices(
  json("../generated/hooks-config.json"),
  "hooks-config",
  ("stale-gate", "refresh-arms", "on-rm", "dir"),
)

`[[on.flip]]` runs actions when `mt flip` changes a task's status, and
`[[on.rm]]` runs them when `mt rm` removes a task. An action prints a message,
lists tasks or runs a command, and a gate can refuse the write.
`[[on.add]]` runs on `mt add`: #link(u("/hooks/add/"))[Add hooks].

= Hook timing

`when` is a #link(u("/filters/"))[filter expression] over the task as it
stands before the write, and `status.name == "wip"` matches a task leaving
`wip`. `into("name")` matches a flip that stamps the status `name`.
`into_terminal()`
matches a flip into any status the legend marks `terminal = true`. A hook that
acts on a closed task references the class, not each status. An empty `when`
matches every write. `mt` checks each `into()` against the
#link(u("/statuses/"))[status legend] when it loads the config, and refuses
`into_terminal()` in a legend with no terminal status. A removal stamps no
status, so `into()` and `into_terminal()` are config errors in an `[[on.rm]]`
`when`.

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

`before` and `after` are lists, and each action sets one kind:

#let actions = (
  json("../generated/config-schema.json")
    .at("$defs")
    .at("FlipAction")
    .properties
)

#table(
  columns: (auto, 1fr),
  table.header([Action], [Effect]),
  [`{ show = "text" }`], schema-desc(actions.show.description),
  [`{ list = "filter", title = "..." }`], schema-desc(actions.list.description),
  [`{ run = "command" }`], schema-desc(actions.run.description),
  [`{ dir = ".archive" }`], schema-desc(actions.dir.description),
  [`{ gate = true }`], schema-desc(actions.gate.description),
)

`title` heads a `list`'s table, and `message` replaces the advice a refusal or
a failure prints. A bare `@view` in `list` also applies that
#link(u("/named-sets/#views"))[view]'s sort. Actions run in the order written. A
gate that refuses stops the actions after it, and the task file stays
untouched. When a command fails, `mt` adds a line saying what happened to the
write. A gate that fails refuses the write, and the refusal prints the command
it ran and the exit code.

`before` runs before the write, so a gate can still refuse it. `after` runs
once the write has landed, once per task the hook's `when` matched, and cannot
refuse anything.

`show`, `list` and the output of a passing command print only when stdout is a
terminal and `--quiet` isn't set. A failing command prints its output either
way. `mt rm` has no `--quiet`, and its hooks print only to a terminal.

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

`--force` takes a flip past a failing gate, with or without `run`, and records
in the status note which check it skipped: the command, or the `message` of a
gate with no `run`. `mt rm` has no `--force`.

A `run` command, gate or not, runs from the project root with these
variables set:

// Each row carries its own name as `<hook-env-name>`, so `just docs::facts`
// reads back the rows this table renders rather than the fact it was built
// from. A row the table drops takes its marker with it, and the gate fails.
#table(
  columns: 2,
  table.header([Variable], [Value]),
  ..hook-env-rows
    .map(row => (
      [#metadata(row.name) <hook-env-name>#raw(row.name)],
      eval(row.carries, mode: "markup"),
    ))
    .flatten(),
)

An array doesn't get a shell, so `$MINDTAPE_TASK_FILE` in one of its items stays
as written. The program reads the variable itself.

= After the write

`after` runs once the write has landed, once per task the hook's `when` matched.
`gate` is a config error there. A command that exits non-zero prints its output
and a warning, and the write still exits zero. `message` replaces that warning's
advice.

`mt flip` revalidates the batch after every `after` action. The check then sees
the file where `after` left it. `mt add` runs `after` once the file lands, and
`mt rm` once the file has left the tree.

That is the phase a project refreshes what its own write staled. This repo
flips a task with `mt wip` or `mt done`, and either write stales the two
untagged #just.check() arms that read `truth/tasks/**`. The hook below
refreshes them. It has no `when`, and every landed task runs it:

#raw(
  render-slices(
    own,
    (("refresh-arms", "refresh the arms the flip staled"),),
    comment: "#",
  ),
  lang: "toml",
  block: true,
)

A two-target `mt flip` runs that hook twice, once per task. A `run` waits for
`mt allow` like every other one.

= Moving a task

`dir` moves the task's file into a project-root-relative folder, keeping its
name. It belongs in `after`: a `dir` in `before` is a config error, and so is
one that shares an action with another kind.

#raw(
  render-slices(
    own,
    (("dir", "the flip that archives a finished task"),),
    comment: "#",
  ),
  lang: "toml",
  block: true,
)

#link(u("/cli/mv/"))[`mt mv`] owns the folder grammar, the edge rewrites and the
off-board case.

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

`[[on.rm]]` runs actions when `mt rm` removes a task. It takes the same `when`,
`before` and `after` as `[[on.flip]]`, and its `when` reads the task as it
stands before the file goes:

#raw(
  render-slices(own, (("on-rm", "a gate on the removal"),), comment: "#"),
  lang: "toml",
  block: true,
)

`mt rm` runs every matching hook's `before` actions before it writes anything.
A refusal leaves every file where it was. Its `after` actions run once the
files have left the tree. `mt rm --dry-run` doesn't run a hook.
`[rm] default-filter` stays the command's own config, not a hook.

= Trust and portability

A hook's `run` command is as trusted as a `Justfile` recipe or a git hook, and
#link(u("/cli/allow/"))[`mt allow`] covers the approval. Until you run it, a
gate with `run` refuses the write and names `mt allow`, and `--force` takes a
flip past it. `mt` skips a `run` without `gate`, and an `after` `run`, and warns
once with the commands it did not run. A gate with no `run` doesn't need
approval.

The two shells don't share syntax, so a project used on both writes the command
as an array, such as `run = ["cargo", "test"]`. `mt` starts the program itself
and passes each item as one argument on every platform. The program must be one
the platform can start, not a shell script on Windows. `mt allow` lists an
array as written, and turning a string into an array, or back, asks again.

`mt check`, `mt ls` and the other read commands don't run a hook. A hook is a
config error when its `when` doesn't parse or its action doesn't set a kind.
Every command then fails until you fix it.
