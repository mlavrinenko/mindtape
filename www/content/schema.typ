#import "../utils/page.typ": page
#import "../utils/ui.typ": callout, terminal
#import "../utils/site.typ": u
#import "../utils/canonical-field-notes.typ": canonical-field-notes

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

`applied` says which #link(u("/named-sets/"))[view] or
#link(u("/conditions/"))[`[[ls.rules]]` entry] set the
listing. `rule` is the label of the matching `[[ls.rules]]` entry, or `null`.
`facets` contains the listing's three #link(u("/cli/ls/"))[facets], `filter`,
`sort` and `columns`, each as `{from, value}`. `value` is what the listing
used, and `from` says where it came from: a view, a rule label, `manual` for a
value given on the command line, or `match-all` for the built-in default.
`superseded` is `true` when the matching rule set at least one of them and the
command line overrode them all.

`truncated` is `null` when the listing shows every match. When `-n` or
`--skip` cut it, `truncated` is `{shown, total, next_skip}`, and
`mt ls --skip <next_skip>` with the same arguments shows the next page.

`retired` lists the stems that a #link(u("/filters/"))[`touches()`] call
found in commit trailers and that no task has, such as tasks `mt rm` removed.
It's `[]` when no filter calls `touches()`.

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
one record. Every command output has its own file, and the odd names map to
their command:

#table(
  columns: (auto, auto),
  table.header([Schema], [Command]),
  [`preset-ls`], [`mt preset ls --json`],
  [`set-ls`], [`mt @set ls --json`],
  [`set-check`], [`mt @name check --json`],
  [`at-project`], [`mt at <name> --json`, project shape],
  [`at-set`], [`mt at <name> --json`, set shape],
  [`describe`], [`mt add --describe=json`],
  [`config-show`], [`mt config show --json`],
  [`allow-status`], [`mt allow --status --json`],
  [`dict`], [`mt dicts <name> --json`],
)

The rest take their command's name: `ls`, `add`, `check`, `graph`, `eval`,
`board`, `at`, `packs`, `dicts` and `templates`.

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

- `project` is the project's name and `path` its directory.
- `hidden` is `true` for a row the board's `hide` filter leaves out of the
  table. The `projects` array still includes it.
- `cells` maps each column name to its value. A `filter` column contains a
  count, and a `top` column contains `{id, title, file}` for the first task it
  ranks, or `null` when no task matches. A column that fails to run contains
  `{error}` in place of either.
- A project whose config won't load has `project`, `path` and `error`, and no
  `cells` or `hidden`.

#callout("tip")[
  #link(u("/import-export/"))[Import & export] has recipes that write and read
  this schema.
]
