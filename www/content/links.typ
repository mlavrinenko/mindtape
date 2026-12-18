#import "../utils/page.typ": page
#import "../utils/ui.typ": diagram, terminal
#import "../utils/site.typ": as-word, u
#import "../utils/link-kind-notes.typ": link-kind-notes
#import "../utils/slices.typ": checked-slices, render-slices
#import "../utils/config-ref.typ": config-keys-table, config-values-table

#let meta = (
  route: "/links/",
  label: "Task links",
  title: "Task links",
  summary: "Typed links between tasks, the default and custom link kinds, and what `mt check` refuses.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

// The task and config blocks are slices of examples/links/, which
// `just check-examples` validates. The transcripts are runs against it and a
// copy of it, made by www/generate-model.sh, which also draws its graph.
#let schema = json("../generated/config-schema.json")

// The default kinds and their rules come from the `mindtape:links` pack's
// `default_kinds()`, read back through link-kinds.json. A kind with no note
// fails the page build.
#let link-kinds = json("../generated/link-kinds.json").kinds
#for kind in link-kinds {
  assert(
    kind.name in link-kind-notes,
    message: "www/utils/link-kind-notes.typ has no note for the link kind "
      + kind.name,
  )
}
// The rules of a kind, as the sentences that follow its note.
#let kind-rules(kind) = {
  if kind.blocking [ Until then, `mt` blocks the task.]
  if kind.acyclic [ `mt check` refuses a cycle of these edges.]
  if (
    kind.max != none
  ) [ A task has at most #as-word(kind.max).]
}
#let slices = checked-slices(
  json("../generated/links.json"),
  "links",
  ("depends-on-related", "supersedes-and-edge", "duplicates"),
)
#let kinds = checked-slices(
  json("../generated/links-config.json"),
  "links-config",
  ("kinds",),
)

Use `links:` to say how a task relates to others: it depends on one, it's
part of another, it replaces a third. Each edge has a kind and a target. The
target is the path from this file to the other task's file, as
#link(u("/concepts/"))[Concepts] explains. `mt check` reports a target that
doesn't resolve to a task, a cycle of an `acyclic` kind, and an edge missing a
note its kind requires.

In rules and filters, each `links` edge keeps the target as written in its
`task` field. The derived read-only `path` is the resolved local target's path
from the project root, with `/` separators. It reads `none` when the target is
missing or external or no loaded set is in scope. Compare `t.path == l.path`
to find the task an edge points to. You cannot set `path` in an edge, and the
task's JSON output omits it.

= Writing edges by hand

Write each edge with `edge("<kind>", ...)`: it takes one or more targets and
an optional trailing note, and returns an array. You join two or more with `+`:

#raw(
  render-slices(slices, (
    (
      "depends-on-related",
      "three kinds joined with +, and the note related requires",
    ),
    ("duplicates", "the duplicate targets the task it repeats"),
  )),
  lang: "typ",
  block: true,
)

An array of calls means the same as `+`. `edge` works for every kind,
including one you declare in config:

#raw(
  render-slices(slices, (
    (
      "supersedes-and-edge",
      "an array mixing a default kind with the project's discharged-by",
    ),
  )),
  lang: "typ",
  block: true,
)

= The default kinds

The `mindtape:links` pack declares these #as-word(link-kinds.len()) kinds.
A project inherits them when its config declares no `[[tasks.links.kinds]]`,
and can rename, override or replace them, as
#link(u("/links/#project-declared-kinds"))[Project-declared kinds] explains.
The `parent` kind holds the `hierarchy` role and `recurred-from` the
`recurrence` role. The other kinds carry only their own rules.

#table(
  columns: 2,
  table.header([Kind], [An `edge("<kind>", "target.typ")` means]),
  ..link-kinds
    .map(kind => (
      raw(kind.name),
      [#link-kind-notes.at(kind.name)#kind-rules(kind)],
    ))
    .flatten(),
)

= Parents and progress

Each task gets two computed fields from the edges that target it of the kind
holding the `hierarchy` role (`parent` by default). `children` counts those
tasks. `progress` is the share of them in a
#link(u("/statuses/#the-default-legend"))[terminal] status. A cancelled child
then counts as finished. In the table, the `progress` column shows the
counts:

#terminal("links-progress")

A filter, `--sort`, `--json` and `--format csv` read `progress` as a fraction
from 0 to 1, so `mt ls 'progress == 1 and not terminal'` lists the parents ready
to close. A task without children has no `progress`. It prints as `null` in
JSON and an empty cell in the table, and a comparison such as `progress < 1`
never matches it.

`mt flip` won't move a parent with unfinished children into a status that's
both terminal and `unblocked`. See #link(u("/statuses/"))[Statuses].

= Writing edges with `mt link`

Working out a relative path by hand is fiddly. `mt link <task> <kind>
<target>` adds the edge and writes the path for you. You name a target the way
you name any task, by its #link(u("/concepts/#identity"))[stem], the
#link(u("/cli/ls/"))[stem hash] `mt ls` prints, or a path, and a path starts
at the linking file. A stem or a hash finds the task in any folder, and
`mt link` writes the path from the linking file to it. If the edge is already
there, `mt link` leaves it alone:

#terminal("links-write")

== The `--apply` map

To add many edges at once, `mt link --apply <file>` merges a map of task to
kind to targets, from YAML or JSON. Pass `-` to read it from stdin. A target
is a stem string, or a `target` and `note` mapping when the edge needs a
note. A kind with one target takes the bare string, and a kind with two or more
targets takes a list. A map and its run:

#terminal("links-apply")

The #link(u("/cli/link/"))[`mt link` page] lists its other flags, such as
`--replace` and `--dry-run`.

= Project-declared kinds

A task writes any configured kind with `edge("<kind>", ...)`, like the
`discharged-by` edge above. The #as-word(link-kinds.len()) default kinds come
from the public `mindtape:links` pack, which a project inherits when its config
declares no `[[tasks.links.kinds]]`. Declaring any list replaces the defaults
whole. An entry with a default's name overrides that rule. An entry with a
different name renames the kind. Write `[tasks.links] kinds = []` to disallow
all edges. `examples/links/` restates the defaults before declaring four kinds
of its own:

#raw(
  render-slices(
    kinds,
    (
      (
        "kinds",
        "three kinds whose targets are outside the backlog, and one that allows a task one edge",
      ),
    ),
    comment: "#",
  ),
  lang: "toml",
  block: true,
)

#config-keys-table(schema, "tasks.links.kinds")

`validate` takes one of these values:

#config-values-table(schema, "TargetValidator")

A kind whose `validate` isn't `local-task-path` accepts a target outside the
backlog: a URL, a commit or a ticket. `mt check` reports a target that
doesn't fit the validator, and names the kind, the validator and the value.
`mt` never resolves such a target to a task. It leaves it out of `max`, of
cycle checks and of readiness, even when the kind sets `blocking`. `mt graph`
draws each such target as a leaf node.

A `local-task-path` kind binds engine behavior through its own flags and
`role`, never its name. `blocking = true` keeps the task from being ready
while a target stays unfinished, and drives `topo` and `blocks`. `acyclic = true`
makes `mt check` refuse a cycle of the kind's edges. One kind may hold the
`hierarchy` role, feeding `children`, `progress` and the close guard
(`parent` by default), and one may hold the `recurrence` role, the edge
`mt recur` walks and writes (`recurred-from` by default). Each role may sit on
at most one kind, and only on a `local-task-path` kind. Config load refuses
duplicate kind names, a role on a kind that isn't `local-task-path`, and a
second kind claiming the same role.

= The graph

To see the edges, `mt graph` prints the tasks and the resolved `links:` edges
between them as a Graphviz DOT graph, or as a Mermaid flowchart with
`--format mermaid`. Pass a filter to graph only the tasks that match, and
`--no-terminal` to leave out the finished ones. A filter also drops an edge
whose other end it hides. Each task node shows its title and status. A ready
task is green, a blocked one red and a finished one gray. It draws `parent`,
recurrence and cross-reference edges too, not only the blocking kinds, and
renders a target of a kind outside the backlog as a leaf node. Each edge
between tasks takes its style from its configured local kind's `blocking`
flag and `role`, never its name. An undeclared kind uses a neutral line. A
`blocking` kind draws a dependency edge, a `hierarchy` role a parent edge, a
`recurrence` role a chain edge, and any other kind a cross-reference. The
graph of `examples/links/`, the project this
page quotes:

#diagram("links-graph", [`mt graph` on `examples/links/`, drawn by Graphviz])
