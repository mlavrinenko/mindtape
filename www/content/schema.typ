#import "../utils/page.typ": page
#import "../utils/ui.typ": callout, terminal
#import "../utils/site.typ": u
#import "../utils/canonical-field-notes.typ": canonical-field-notes
#import "../utils/schema-ref.typ": schema-keys-table, schema-outputs-table

#let meta = (
  route: "/schema/",
  label: "Canonical schema",
  title: "Canonical schema",
  summary: "The task records `mt ls --json` prints, what `mt import` reads, and every machine output's schema.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

`mt ls --json` prints each task as one JSON record, and `mt import` reads the
same records back and writes `.typ` files, so a program written against this
page works in both directions. `CanonicalTask` in
`crates/mindtape/src/model/canonical.rs` is the Rust type behind it.

= Fields

A field counts as #strong[authored] when it has a value written in the task
file. `mt import` writes each authored field back into the file it creates. A
#strong[computed] field comes from the file or the project, and `mt import`
ignores it.

#let fields = json("../generated/canonical-fields.json")
#let notes = canonical-field-notes
#for field in fields {
  assert(
    field.name in notes,
    message: "www/utils/canonical-field-notes.typ has no note for the record field "
      + field.name,
  )
}
#table(
  columns: (auto, auto, 1fr),
  table.header([Field], [Kind], [Notes]),
  ..fields
    .map(f => (
      raw(f.name),
      notes.at(f.name).kind,
      notes.at(f.name).note,
    ))
    .flatten(),
)


A record read by `mt import` needs only `title`. A missing key reads as
`null` or empty, so an adapter can leave out every field it has no value for.

Every authored field survives `mt ls '' --json` followed by `mt import`. `id`
and `file` come back the same too, unless the import renames the file.
#link(u("/import-export/#round-trip"))[Import & export] runs that round trip
and says when a name changes.

= Kinds

A task's kind is an extension field. A record carries it under `extras`,
keyed `x-kind`, and no core field names it. `x-kind` is the field's name, and a
project declares it in `[tasks.fields.x-kind]`. The eight commit-type values
`feat`, `fix`, `refactor`, `docs`, `test`, `dev`, `decision` and `milestone`
are the vocabulary `mindtape:tasks` shares. A project that doesn't extend the
pack declares its own values, as `examples/own-kind/` does with `feature` and
`chore`.

The 0.6.0 prelude drops the core `kind`, and the archived 0.5.0 snapshot
still declares it. #link(u("/config/extension-fields/#retired-fields"))[Retired
  fields] says how a project keeps a terminal task filed against 0.5.0.

= A record

A task from `examples/round-trip/`:

#terminal("schema-record")

Every key is present whether the task sets it or not, so your program can test
the value and skip checking whether the key exists.

= Priority

`priority` prints the value as the task wrote it, so `mt import` can write
the same call back. A number or a label prints bare. A framework call such as
`ice(...)` prints as an object of the framework's name and inputs, plus the
`score` the project's config computes from them. `score` is `null` when the
config can't compute it, and `mt import` ignores it. `examples/dsl/` has one
of each:

#terminal("schema-priority")

= The listing

`mt ls --json` wraps the records in one object. Here `jq` replaces the records
with their count:

#terminal("schema-envelope")

The first key is `$schema`, a URL to this object's schema. `mt schema ls`
prints the same bytes, so a program can check the URL it read. `mt import`
accepts input without `$schema`, such as a bare array of records.

Every object output has `$schema` first, with its payload keys flat
beside it. `mt eval --json` wraps one task record under its own `eval` schema.
The `task` schema describes the bare record `mt ls` puts in `tasks`.

#schema-keys-table(
  json("../generated/schema-ls.json"),
  ("", "applied", "applied.facets", "truncated"),
)

`mt ls --skip <next_skip>` with the same arguments shows the page `truncated`
names. `retired` lists the stems a #link(u("/filters/"))[`touches()`] call found
in commit trailers and that no task has, such as tasks `mt rm` removed.

= Every output

`mt schema` lists each machine output with its version and the URL its
`$schema` names:

#terminal("schema-list")

The URL ends in `/schema/output/<name>/<version>.schema.json`. The version
changes only when a change could break an earlier consumer. A compatible
addition updates the file in place. An incompatible one adds a new version and
leaves the old file, so a stored URL still resolves after an upgrade. The gates
hold that split. A breaking edit to a recorded version fails until the tree
adds a version and leaves the old file untouched. A new version whose change
is compatible also fails, because that change belongs in the current file.
`docs/contributing/gates.md` lists the compatibility rules. `task` describes
one record, and every command output has its own file:

#let cmd(s) = raw(s)
#schema-outputs-table(json("../generated/schema-outputs.json"), (
  add: cmd("mt add --json"),
  allow-status: cmd("mt allow --status --json"),
  at: cmd("mt at <name> --json"),
  at-project: cmd("mt at <name> --json"),
  at-set: cmd("mt at <name> --json"),
  board: cmd("mt board --json"),
  check: cmd("mt check --json"),
  config-show: cmd("mt config show --json"),
  describe: cmd("mt add --describe=json"),
  dict: cmd("mt dicts <name> --json"),
  dicts: cmd("mt dicts --json"),
  eval: cmd("mt eval --json"),
  graph: cmd("mt graph --json"),
  ls: cmd("mt ls --json"),
  packs: cmd("mt packs --json"),
  preset-ls: cmd("mt preset ls --json"),
  set-check: cmd("mt @<name> check --json"),
  set-ls: cmd("mt @<name> ls --json"),
  task: cmd("mt ls --json"),
  templates: cmd("mt templates --json"),
))

A released binary names
`https://raw.githubusercontent.com/mlavrinenko/mindtape/main/schema/output/...`,
so the URL always resolves to the newest published copy. A working-tree build
points at its checkout through `MINDTAPE_SCHEMA_BASE`, which the dev shell sets to
`file://$mt_root/schema/output`. `mt install` writes the same files under the
config directory, `~/.config/mindtape/schema/output/...` (or
`$MINDTAPE_CONFIG_HOME/mindtape/...`), so an offline editor can use the
installed copy. Each later install refreshes them, so a newer binary's schema
replaces the installed copy without `--force`.

`mt schema --write` records every current schema under `schema/output/`, and
`mt schema --check` fails, naming each missing or changed file. The test suite
runs that check. The docs gate fails when a doc or a capture points at a schema
URL with no file, so a stale link cannot resolve.

= Many projects

A #link(u("/read-many-projects/"))[set] such as `@work` reads every project it
contains. `mt @work ls --json` prints one object whose first key is `$schema`
and whose `projects` key contains one listing object per project, in set
order. Each listing has the keys above, plus `project`, the name `mt at <name>` shows, and
`error`. `error` is `null` when the project listed, and the message when it
failed, in which case `tasks` is `[]` and `applied` is `null`. Here `jq` cuts
each listing down to its task ids:

#terminal("schema-set-ls")

`mt @work board --json` wraps its rows the same way: `$schema`, then a
`projects` array with one object per project and not per task. Here `jq` cuts
it to that array:

#terminal("schema-set-board")

#schema-keys-table(json("../generated/schema-board.json"), ("", "projects"))

A `filter` cell is a count, a `top` cell is `{id, title, file}` for the first
task it ranks or `null` when none matches, and a column that fails to run
carries `{error}` instead. A row whose config won't load has `project`, `path`
and `error`, and no `cells` or `hidden`. The `projects` array still includes a
row the board's `hide` filter leaves out of the table.

#callout("tip")[
  #link(u("/import-export/"))[Import & export] has recipes that write and read
  this schema.
]
