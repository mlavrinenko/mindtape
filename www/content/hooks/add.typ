#import "../../utils/page.typ": page
#import "../../utils/site.typ": u
#import "../../utils/slices.typ": checked-slices, render-slices
#import "../../utils/config-ref.typ": config-keys-table

#let meta = (
  route: "/hooks/add/",
  label: "Add hooks",
  title: "Add hooks",
  summary: "`[[on.add]]` declares defaults for a new task: a field, a list item, or the folder its file goes in.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

#let schema = json("../../generated/config-schema.json")

// Both blocks are slices of examples/docs-shapes/, which `just check-examples`
// validates, so a key that stops loading fails before a page can show it.
#let own = checked-slices(
  json("../../generated/add-hooks-config.json"),
  "add-hooks-config",
  ("on-add", "on-add-derive"),
)

`[[on.add]]` declares defaults for a new task. A `before` action sets fields,
appends to list fields, or chooses where the task's file goes:

#raw(
  render-slices(own, (("on-add", "a field and a destination"),), comment: "#"),
  lang: "toml",
  block: true,
)

#config-keys-table(schema, "on.add.before")

`after` holds the commands a hook runs once the file lands, once per hook whose
`when` matched. It takes the same actions as an `[[on.flip]]` `after` list.
`gate` is a config error there, and a failing command only warns. `mt add` runs
it after the write. A command then reads the task it just filed.

One `before` action cannot use the same field in more than one of the three. `mt`
refuses `set.dir`: `dir` is a destination, not a field. `when` is a
#link(u("/filters/"))[filter expression] over the new task.
`template == "name"`, `template != "name"` and `from_template("name")` test
the template `mt add` used, and the name must be a known template. A bare
`template`, another operator, a non-literal name and an unknown template are
config errors. An empty `when` fires on every add.

`dir` is a project-root-relative template. `{template}` expands to the template
name, and `{title}`, `{x-difficulty}`, `{x-due}`, `{start}` and any
declared `x-` field of a scalar type expand to the task's fields, after the
action's `set` and `append`. `{date}`, `{date:FMT}`, `{yy}`, `{mm}` and `{dd}`
expand to the date, in the same
#link(u("/cli/add/#task-file-names"))[format as `[tasks.naming] stem`]. That date
is today's, or the one `MINDTAPE_NOW` pins, so
`dir = "tasks/{date:YYYY}-{date:MM}"` files a task under its month. A macro's
value must be one path component: a title with a `/` fails when `mt add` files
the task, and so does `{date:YYYY/MM}`. The literal `""` is the project root,
and a hooked add refuses it unless a configured root covers the project root.
An unknown macro, an absolute path, or an empty, `.` or `..` component is a
config error. `mt` refuses a hook `dir` outside every configured root at add
time once the hook fires, and an explicit `--dir` outside every root when you
enable hooks too.

Add hooks merge across packs and layers like `[[on.flip]]`, as
#link(u("/hooks/#hook-names"))[Hook names] describes.

= What wins

Hooks run in declaration order, and each `when` sees the task as the earlier
hooks left it. An explicit `--set field=…`, a positional title and a value
typed in `--edit` win over a hook `set` on the same field. An explicit `+=`
does not win, and hook appends accumulate. A later `set` replaces the draft
value, so it drops the appends before it. An explicit `--dir` wins over a hook
`dir`, which is then not expanded at all. `--no-hooks` skips the hook list.

An action may compute a value instead of writing a literal, and a `dir` may
come from one too:

#raw(
  render-slices(
    own,
    (("on-add-derive", "a derived field and a derived destination"),),
    comment: "#",
  ),
  lang: "toml",
  block: true,
)

The function receives the task as it stands, minus every field the draft cannot
answer (its `id` and `file`, its `path` and `dir`, the graph facts and the
derived values), plus `template`. `mt` refuses a field value that does not fit
the field, or a derived `dir` outside every root.

A `when` reads the same draft, so it refuses those unsafe fields too. It also
refuses `ready()`, `blocked()` and `count(...)`: their answer depends on the
filed set, which does not include the task yet. An `old("field")` in `when`
reads the task before any hook ran, so a later hook can test what an earlier
one changed. It reads only, works wherever a value belongs
(`matches(old("title"), …)` too), and exists only in an `[[on.add]]` `when`.
It refuses every field the draft cannot answer, including `id`, `path`, `dir`,
`file`, `depth`, `topo`, `blocks`, `children`, `progress` and every
`derived.<name>`.

`mt add` prints each action it applies on stderr, naming the hook. Pass
`--no-hooks` to skip every hook. Explicit `--set` values still apply. A
`[[tasks.rules]]` assertion on `dir` can hold the layout a hook chose, and
`mt add` checks it before it writes.
