#import "../utils/page.typ": page
#import "../utils/site.typ": u
#import "../utils/config-ref.typ": (
  config-gate, config-keys-table, config-sections-table,
)
#import "../generated/just.typ" as just

#let meta = (
  route: "/config/",
  label: "Configuration",
  title: "Configuration",
  summary: "Where `mt` reads its config, how the four layers merge, and which page explains each config section.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

A project's config is in `.mindtape/config.toml` at its root. Every key is
optional. Any key you leave out takes its value from the floor, the defaults
built into `mt`. To see what `mt` ends up with, `mt config show --resolved`
prints it as TOML with every default filled in. `mt config show` alone prints
just what the layers set, and `--origin` lists the files they came from (see
#link(u("/cli/config/"))[`mt config`]).

`--resolved` checks each key against the config schema first. Every key the
schema doesn't carry fails at its own file and line, rather than printing a
line `mt` ignores. Where a near match or the `[dicts.<name>]` spelling
applies, the refusal hints it. The view without `--resolved` keeps printing
what the layers declare.

= Layers

`mt` merges four layers, from lowest precedence to highest:

+ the floor built into `mt`
+ `mindtape/defaults.toml` in your config directory, such as
  `~/.config/mindtape/defaults.toml` on Linux
+ each `.mindtape/defaults.toml` from the project root up to your home
  directory, farthest first, with the nearest one last
+ the project's `.mindtape/config.toml`

Tables merge key by key, so if you set `[ls] hyperlinks`, you keep the
floor's `[ls.columns]`. A scalar or an array replaces the lower layer's value
whole, so your `[[tasks.status]]` replaces the floor's
#link(u("/statuses/"))[status legend]. An empty array removes the floor's
value, so `[tasks] status = []` leaves the status field unconstrained.

Eight arrays work differently. `[[tasks.rules]]`,
`[[tasks.body.headers.rules]]`, `[[tasks.body.content.rules]]`,
`[[commits.rules]]`, `[[on.flip]]`, `[[on.add]]`, `[[on.rm]]` and
`[[tasks.collectors]]` collect the entries of every layer and of every
#link(u("/packs/"))[pack] a layer adopts. An entry replaces a lower
layer's entry with the same `name`, in its place, so you can change one
inherited rule and keep the rest. Two entries with the same `name` in one
layer's array are a config error that reports both. An `[[on.flip]]`,
`[[on.add]]` or `[[on.rm]]` entry with no `name` always appends, as
#link(u("/hooks/#hook-names"))[Hook names] says. `extends` and `disable`, which
adopt a pack and drop a rule, are on #link(u("/packs/"))[Packs].

`[go] editor` and `[add] editor` name a program that `mt` runs, as a checker
or a flip `run` does. They wait for #link(u("/cli/allow/"))[`mt allow`], so a
clone can't start a program before you have read it. Until then `mt` tries
`$VISUAL`, then `$EDITOR`, and warns once with the command it is waiting to
run. With neither set, `mt go` fails and `mt add` opens `vi` (`notepad` on
Windows). An editor in
your own `mindtape/defaults.toml` doesn't need approval. An ancestor's
`.mindtape/defaults.toml` does, since it can be inside a clone.

`[add] verify-when` decides whether `mt add` checks the task it files:
#link(u("/templates/filling/#when-mt-add-verifies"))[Filling a template].

A `run` in `[[tasks.waits]]` or `[[on.flip]]` takes a string or an array:
#link(u("/hooks/#trust-and-portability"))[Trust and portability].

Write a rule's `message` as the next step: an imperative in lower case, with no
trailing period or em dash, such as `move Environment after AS-IS`.

= Environment variables

#table(
  columns: 2,
  table.header([Variable], [Effect]),
  [`MINDTAPE_CONFIG_HOME`],
  [Replaces the config directory: where `mt` reads the second layer and where `mt install` writes `config.schema.json` and `at.schema.json`. You write `presets/` and `at.toml` there yourself, and `mt` reads them. #link(u("/read-many-projects/"))[Read many projects] covers `at.toml`, and #link(u("/cli/board/"))[`mt board`] lists its board keys.],

  [`MINDTAPE_DATA_HOME`],
  [Replaces the data directory. `mt install` writes the `@local/mindtape` package under its `typst/packages`, and task files resolve it from there.],

  [`MINDTAPE_CACHE_HOME`],
  [Replaces the cache directory. Each fetched #link(u("/packs/sources/#packs-from-a-git-source"))[pack source] sits in its `mindtape/packs/`.],

  [`TYPST_PACKAGE_PATH`],
  [Moves the package directory Typst reads, for `mt` too, unless you set `MINDTAPE_DATA_HOME`. See #link(u("/quickstart/#local-typst-packages"))[Local Typst packages].],

  [`MINDTAPE_NOW`],
  [Sets today's date, which `mt` uses for status dates, for `now()` and `stale()` in filters, and in `mt recur`. Takes `YYYY-MM-DD` or an RFC 3339 timestamp, whose date part `mt` uses as written.],

  [`MINDTAPE_WORKTREE`],
  [Selects the project, like `-w`. See #link(u("/agents/"))[For AI agents].],

  [`MINDTAPE_PRINCIPAL`],
  [Fills a required `x-assignee` in `mt add` when the project's `[tasks.fields.x-assignee]` declares `env`. See #link(u("/config/extension-fields/"))[Extension fields].],
)

The `MINDTAPE_` directory variables work on every platform. The platform's
own lookup reads `XDG_CONFIG_HOME`, `XDG_DATA_HOME` and `XDG_CACHE_HOME` on Linux only, so for a
test or a sandbox that must not see your own setup, set these instead. Set but
empty, each one means there's no such directory. `mt` then doesn't read a
global layer, resolve a global package, or find an installed pack source.
#just.check-examples() runs that way. Each example project then reads the
prelude beside it.

With `MINDTAPE_NOW` unset or empty, today is the system clock's local date,
using `TZ` on Unix and the system time zone on Windows. A local date keeps a
task in the day you filed it, even at 01:00. A date in a task file has no
time zone. A `MINDTAPE_NOW` that isn't a date is an error that reports the
variable.
= Editor schema

`mt install` writes a JSON Schema for `.mindtape/config.toml` into the config
directory, and each later install refreshes it. `mt init` starts the config
with a `#:schema` line that points at the published copy, so an editor with
tombi or Taplo completes keys and checks values as you type. `mt` reads that
line as a TOML comment.
#link(u("/cli/init/"))[`mt init`]'s `--schema` and `--no-schema` flags change
it.

= Presets

`mt init --preset <name>` writes a preset as the project's config. A preset
may have an `[overlay]` table, which `mt init` merges over the rest of the
preset. Tables merge key by key, and any other value in the overlay replaces
the preset's. You get one file, with no comments and no `[overlay]`.

`mt init` can adopt a #link(u("/packs/"))[pack] from an answer instead of
copying a preset's keys. `--priority ice-strict` writes
`extends = ["mindtape:ice"]`. The project then gets the pack's fixes when `mt`
upgrades. When the answers adopt more than one pack, `mt init` folds them into
one `extends` line near the top of the file.

= Sections

The table lists every top-level section, with the description `mt config schema`
prints for it. The docs build fails if the schema has a section the table
leaves out.

// config-sections orders the rows and labels each in TOML syntax. The
// descriptions come from the schema. config-gate panics when a schema
// property is missing here or a row names no property.
#let schema = json("../generated/config-schema.json")
#let config-sections = (
  ("tasks.roots", "[tasks] roots"),
  ("tasks.status", "[[tasks.status]]"),
  ("tasks.priority", "[tasks.priority]"),
  ("tasks.difficulty", "[tasks.difficulty]"),
  ("tasks.estimate", "[tasks.estimate]"),
  ("tasks.recur", "[tasks.recur]"),
  ("tasks.naming", "[tasks.naming]"),
  ("tasks.id", "[tasks.id]"),
  ("tasks.fields", "[tasks.fields.<name>]"),
  ("tasks.retired", "[tasks.retired]"),
  ("tasks.schema", "[tasks.schema]"),
  ("tasks.body.headers", "[tasks.body.headers]"),
  ("tasks.body.content", "[tasks.body.content]"),
  ("tasks.derive-tags", "[tasks.derive-tags]"),
  ("tasks.emit-imports", "[tasks] emit-imports"),
  ("tasks.tags", "[tasks.tags]"),
  ("tasks.rules", "[[tasks.rules]]"),
  ("tasks.collectors", "[[tasks.collectors]]"),
  ("tasks.waits", "[[tasks.waits]]"),
  ("commits", "[commits]"),
  ("extends", "extends"),
  ("disable", "disable"),
  ("pack-sources", "[pack-sources.<name>]"),
  ("tasks.comments", "[tasks.comments]"),
  ("tasks.links", "[[tasks.links.kinds]]"),
  ("ls", "[ls]"),
  ("rm", "[rm]"),
  ("retire", "[retire]"),
  ("views", "[views.<name>]"),
  ("dicts", "[dicts.<name>]"),
  ("on", "[[on.flip]], [[on.rm]], [[on.add]]"),
  ("templates", "[templates]"),
  ("add", "[add]"),
  ("go", "[go]"),
  ("format", "[format]"),
  ("project", "[project]"),
  ("typst", "[typst]"),
)
#config-gate(schema, config-sections)
#config-sections-table(schema, config-sections)

These sections have a page of their own:

- `[[tasks.status]]`: #link(u("/statuses/"))[Statuses].
- `[[tasks.rules]]`, `[[tasks.collectors]]`, `[tasks.body.headers]`,
  `[tasks.body.content]`, `[tasks.comments]` and every `required` key:
  #link(u("/rules/"))[Rules].
- `[[tasks.links.kinds]]`: #link(u("/links/"))[Task links].
- `[tasks] roots` and `[tasks.derive-tags]`:
  #link(u("/derived-tags/"))[Derived tags].
- `[tasks.priority]` and `[tasks.difficulty]`:
  #link(u("/priority/"))[Priority].
- `[tasks.estimate]` and `[tasks.estimate.queries]`:
  #link(u("/estimates/"))[Estimates].
- `[tasks.recur]`: #link(u("/recurring/"))[Recurring tasks].
- `[views.<name>]` and `[dicts.<name>]`:
  #link(u("/named-sets/"))[Views & dictionaries].
- `[[on.flip]]`, `[[on.rm]]` and `[[on.add]]`: #link(u("/hooks/"))[Hooks].
- `[[tasks.waits]]`: #link(u("/wait-on-upstream/"))[Wait on upstream].
- `[templates]` and `[add]`: #link(u("/templates/"))[Templates & slots].
- `extends`, `disable` and `[pack-sources.<name>]`:
  #link(u("/packs/"))[Packs].
- `[commits]`: #link(u("/commit-rules/"))[Commit rules]. Its `external-refs`
  lists regexes for trailer values that name work outside the backlog.
- `[ls]` and `[rm]` filters: #link(u("/filters/"))[Filter language]. `[rm]`
  `strategy` is on #link(u("/cli/rm/"))[`mt rm`], and the `[[on.rm]]` hook that
  runs on a removal is on #link(u("/hooks/#removal-hooks"))[Hooks].
- `[[ls.rules]]`, `[ls.columns.<name>]` and `[ls] hyperlinks`:
  #link(u("/cli/ls/"))[`mt ls`].

A `[tasks] roots` entry names where task sources are.
#link(u("/concepts/#which-files-count-as-tasks"))[Which files count as tasks]
says which files under a root `mt` reads. A root's `exclude` lists globs,
relative to the root, whose matches it does not cover. Another root can still
admit them.
