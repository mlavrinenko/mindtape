#import "../utils/page.typ": page
#import "../utils/ui.typ": diagram, terminal
#import "../utils/site.typ": u
#import "../utils/slices.typ": checked-slices, render-slices
#import "../utils/config-ref.typ": config-keys-table

#let meta = (
  route: "/statuses/",
  label: "Statuses",
  title: "Statuses",
  summary: "The `[[tasks.status]]` legend: legal statuses, the moves between them, required notes and the `unblocked` guard.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

// Every block below comes from examples/statuses/, the project
// `just check-examples` validates: the legend is a slice of its config, the
// two status lines are slices of its tasks, and each refusal is a real
// `mt flip` run against a copy of it (www/generate-config-runs.sh). The same
// script draws the legend's moves from the fixture's `mt config show --json`.
#let schema = json("../generated/config-schema.json")
#let legend = checked-slices(
  json("../generated/statuses-config.json"),
  "statuses-config",
  ("open", "on-hold", "closed"),
)
#let lines = checked-slices(
  json("../generated/statuses.json"),
  "statuses",
  ("custom-status", "failed-note"),
)

`[[tasks.status]]` is the status legend: the statuses a task can have, in
lifecycle order. `mt check` reports a task whose status isn't in the list.
Moving a task to another status is a flip, and `mt flip` does it for you.
Each status is also a command, so `mt wip <task>` runs `mt flip wip <task>`.

= The default legend

If you don't declare `[[tasks.status]]`, you get this legend from the
#link(u("/config/"))[config floor], the defaults built into `mt`:

#let floor = json("../generated/floor-legend.json")
#table(
  columns: 4,
  table.header([Value], [Glyph], [Color], [Terminal]),
  ..floor
    .map(e => (
      raw(e.value),
      e.at("glyph", default: ""),
      e.at("color", default: ""),
      if e.at("terminal", default: false) { [yes] } else { [] },
    ))
    .flatten(),
)

A terminal status ends a task. A field required with `not terminal` stops
applying there. `mt rm` with no filter retires every task in a terminal
status.

Declaring `[[tasks.status]]` replaces the whole list, and `[tasks] status = []`
removes the legend, which makes any status legal. An array replaces the lower
layer's value, as #link(u("/config/#layers"))[Layers] says.

= Writing a status

A task's `status:` has a value, the date of the setting, and an optional note.
The prelude has a constructor for common values such as `wip` and `done`,
which takes the note as a trailing block. For any other value, use
`status(...)`, which takes the note as its `note` argument:

#raw(
  render-slices(lines, (
    ("custom-status", "a value the prelude has no constructor for"),
    ("failed-note", "a prelude constructor with its note"),
  )),
  lang: "typ",
  block: true,
)

You can type this line yourself, but `mt flip` writes it with today's date,
so you rarely need to. The #link(u("/dsl/"))[Task DSL] covers the rest of the
field.

= Entry keys

#config-keys-table(schema, "tasks.status")

The legend below sets `to`, `note` and `unblocked`:

#raw(
  render-slices(
    legend,
    (
      ("open", "work starts in wip only once nothing it depends on is open"),
      ("on-hold", "pausing work demands a reason"),
      ("closed", "done reopens to wip; cancelled is a sink"),
    ),
    comment: "#",
  ),
  lang: "toml",
  block: true,
)

= Transitions

`to` lists the statuses a task can move to from this one. The legend of
`examples/statuses/` allows these moves. A terminal status has a double
border:

#diagram("statuses-moves", [The moves `to` allows in `examples/statuses/`])

With no `to` on any entry, a task can move from any status to any other. Once
one entry declares `to`, `mt flip` refuses a move the list doesn't name, and
prints the moves it allows:

#terminal("statuses-transition")

`--force` overrides the refusal. Re-stamping a task with the status it
already has is always allowed, and so is the first status of a task that has
none. An entry with an empty `to` is a sink, which a task leaves only with
`--force`, like `cancelled` above.

`mt check` reports a task whose status the `to` edges can't reach from the
initial status, the first entry that isn't terminal. It checks only the current
status, because a task file stores only the current status.

To get the built-in six statuses with a transition graph, extend the
#link(u("/packs/built-in/#the-rules-in-mindtape-flow"))[`mindtape:flow`] pack. Your own
`[[tasks.status]]` replaces its legend whole, and `mt check` validates the
`to` edges of whichever legend wins.

= Required notes

With `note = "required"`, `mt flip` won't move a task into that status
without `-m`/`--note`:

#terminal("statuses-note")

`mt check` reports a task already in that status whose note is missing or
blank. Require a note on statuses that need a reason nothing else records,
such as `on-hold` and `failed` above. The default is `optional`. The schema
accepts `forbidden`, but it has no effect on a status entry: `mt` never rejects
a status note for being present.

= Unblocked statuses

With `unblocked = true`, `mt flip` won't move a task into that status while
it waits on an unfinished target of a configured local kind marked `blocking`
(`depends-on` in the default pack). See #link(u("/links/"))[Task links]:

#terminal("statuses-unblocked")

`--force` overrides it. `mt check` warns about a task already in such a status
while it's blocked. It's a warning, not an error, because `--force` puts a
task there on purpose, and reopening a dependency puts every finished
dependant there. Set `unblocked` on the statuses where work starts or ends,
like `wip` and `done`. Leave it off statuses that blocked work must still
reach, like `cancelled`.

On a status that's also terminal, `unblocked` requires every child to finish:
every task whose edge of the `hierarchy`-role kind (`parent` by default) names
this one. A child in a terminal status counts as finished. `mt flip` names each
unfinished child, `--force`
overrides, and `mt check` warns about a parent already closed over an
unfinished child. A status that's `unblocked` but not terminal, like `wip`,
lets a parent start while its children are open.
