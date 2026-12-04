#import "../utils/page.typ": page
#import "../utils/site.typ": u
#import "../utils/slices.typ": checked-slices, render-slices
#import "../utils/config-ref.typ": config-gate, config-sections-table
#import "../generated/just.typ" as just

#let meta = (
  route: "/config/",
  label: "Configuration",
  title: "Configuration",
  summary: "Where `mt` reads its config, how the four layers merge, and which page explains each config section.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

// The TOML blocks are slices of checked fixtures, examples/statuses/ and
// examples/rules/, which `just check-examples` validates. /rules/ renders the
// full ast-grep collector from the same fact and asserts its whole key set.
#let slices = checked-slices(
  json("../generated/config-config.json"),
  "config-config",
  ("local-packages",),
)
#let rule-slices = json("../generated/rules-config.json").slices

// The union spelling is a slice of examples/typed-choice/, which
// `just check-examples` validates.
#let union-slice = checked-slices(
  json("../generated/typed-choice-config.json"),
  "typed-choice-config",
  ("union",),
)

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
`[[on.add]]` or `[[on.rm]]` entry with no `name` always appends. `extends` and
`disable`, which adopt a pack and drop a rule, are on #link(u("/packs/"))[Packs].

`[go] editor` and `[add] editor` name a program that `mt` runs, as a checker
or a flip `run` does. They wait for #link(u("/cli/allow/"))[`mt allow`], so a
clone can't start a program before you have read it. Until then `mt` tries
`$VISUAL`, then `$EDITOR`, and warns once with the command it is waiting to
run. With neither set, `mt go` fails and `mt add` opens `vi` (`notepad` on
Windows). An editor in
your own `mindtape/defaults.toml` doesn't need approval. An ancestor's
`.mindtape/defaults.toml` does, since it can be inside a clone.

`[add] verify-when` decides whether `mt add` checks the task it files, as a
condition over the run's own facts. Absent, every run checks.
#link(u("/templates/#when-mt-add-verifies"))[Templates & slots] says what a
skipped check leaves behind.

A `run` in `[[tasks.waits]]` or `[[on.flip]]` takes a string, which runs
through `sh -c`, or `cmd /C` on Windows, or an array such as
`["cargo", "test"]`, which runs its program with no shell.
#link(u("/hooks/#trust-and-portability"))[Trust and portability] says when to pick which.

Write a rule's `message` as the next step: an imperative in lower case, with no
trailing period or em dash, such as `move Environment after AS-IS`. `mt check`
prints it after the rule's name, so phrase it as the action to take.

= Environment variables

#table(
  columns: 2,
  table.header([Variable], [Effect]),
  [`MINDTAPE_CONFIG_HOME`],
  [Replaces the config directory: where `mt` reads the second layer and where `mt install` writes `config.schema.json` and `at.schema.json`. You write `presets/` and `at.toml` there yourself, and `mt` reads them. #link(u("/read-many-projects/"))[Read many projects] covers `at.toml`, and #link(u("/cli/board/"))[`mt board`] lists its board keys.],

  [`MINDTAPE_DATA_HOME`],
  [Replaces the data directory. `mt install` writes the `@local/mindtape` package under its `typst/packages`, and task files resolve it from there.],

  [`MINDTAPE_CACHE_HOME`],
  [Replaces the cache directory. Each fetched #link(u("/packs/#packs-from-a-git-source"))[pack source] sits in its `mindtape/packs/`.],

  [`TYPST_PACKAGE_PATH`],
  [Moves the package directory Typst reads, for `mt` too, unless you set `MINDTAPE_DATA_HOME`. See Local Typst packages below.],

  [`MINDTAPE_NOW`],
  [Sets today's date, which `mt` uses for status dates, for `now()` and `stale()` in filters, and in `mt recur`. Takes `YYYY-MM-DD` or an RFC 3339 timestamp, whose date part `mt` uses as written.],

  [`MINDTAPE_WORKTREE`],
  [Selects the project, like `-w`. See #link(u("/agents/"))[For AI agents].],

  [`MINDTAPE_PRINCIPAL`],
  [Fills a required `x-assignee` in `mt add` when the project's `[tasks.fields.x-assignee]` declares `env`. See Extension fields below.],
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

= Local Typst packages

A task file imports the DSL as `@local/mindtape`, and Typst resolves a
`@local` package from one directory per machine. `mt install` fills that
directory with every prelude version `mt` reads, and `mt`, `typst` and
tinymist all read it. This `mt` reads `0.2.0`, `0.3.0`, `0.4.0`, `0.5.0`,
`0.6.0` and `0.7.0`, and the binary holds a copy of each. A task file then loads even where
the directory has none of them. `mt` refuses an import at any other version at load, with
the supported set and the hint that fits.

#table(
  columns: 2,
  table.header([Platform], [Directory]),
  [Linux],
  [`$XDG_DATA_HOME/typst/packages`, else `~/.local/share/typst/packages`],

  [macOS], [`~/Library/Application Support/typst/packages`],
  [Windows], [`%APPDATA%\typst\packages`],
)

A set `TYPST_PACKAGE_PATH` replaces it on every platform, for all three
tools. `MINDTAPE_DATA_HOME` replaces it for `mt` alone, which suits a test
but hides the package from your editor.

So every checkout on that machine reads whichever `lib/` you installed last.
To pin a project to its own copy, add a `[[typst.local-packages]]` entry. It
resolves the package from a path in the project instead:

#raw(
  render-slices(
    slices,
    (("local-packages", "the prelude two directories up"),),
    comment: "#",
  ),
  lang: "toml",
  block: true,
)

`path` is relative to the project root and may point outside it. An entry
wins over the machine directory for the version its `typst.toml` declares. A
file that imports a supported version the entry doesn't have falls through to
the machine's copy, or to the matching copy built into `mt`. It works for any
`@local/<name>` a task file or an `x-<ns>` helper imports. This repository
pins its own prelude to its `lib/` with one.

`mt install` still writes every supported version to the machine directory.
Your editor's Typst language server, `typst compile` and every project
without an entry read it. `mt fix` never edits a project-local pin. When the
pin declares the same unsupported version an import names, `mt fix` reports
that import unfixable, because rewriting it would change which prelude the
project reads.

= Emitted imports

`mt` rebuilds a task file from the model in one place, `mt import`. The header
it writes holds one `#import "<path>": *` per `[tasks] emit-imports` entry,
then the prelude import, then the blank line and the body. Each entry is a
root-absolute path to a `.typ` module in the project, so a rebuilt body that
calls a project helper still evaluates:

// docs:hand-typed the shape of a project helper no fixture here ships
```toml
[tasks]
emit-imports = ["/truth/prelude/2/lib.typ"]
```

The `: *` wildcard brings in every name the module exports. A wildcard import
shadows an earlier one. The prelude comes last, and its `task`, `status` and
status constructors keep their names whatever a project module exports. A
project helper that means to replace one of those names cannot. `mt` refuses an
entry that is not root-absolute, holds `..`, does not end in `.typ`, or names a
module the project lacks, and it refuses each of them when the config loads. A
project with no entry writes the file `mt` always wrote.

The list is project policy, not a fixed header. `mt import` never reads the
imports a task file carried before. It also never writes a project helper into
the body, where the helper would sit in the prose and repeat on every round
trip.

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

The sections below have no other page.

= Derived fields

A `[[tasks.collectors]]` entry computes a field from the task itself instead of
asking the author to write it twice. The collector's `name` is the field name,
read as `derived.<name>` everywhere a filter, a `--sort`, `mt eval --json` and
`mt ls --json` read a field.

// docs:hand-typed the collector shape is a sketch until a fixture carries one
```toml
[[tasks.collectors]]
name = "changes"
when = "!terminal"
query = { section = "Changes", pattern = "(?m)^\\s*-\\s+`([^`]+)`" }
returns = { type = "array", items = "path" }
```

`query` names what to read. A regex query takes `section`, one heading name or
a heading path, and `pattern`. Each match yields its first capture group, or
the whole match when the pattern has none. `group` picks one explicitly,
counting from 0. The section's text is everything under its heading down to the
next heading of the same or a higher level, the same slice a content rule
reads. A missing section yields an empty list.

A Typst query calls a function from a project module instead:

// docs:hand-typed the Typst collector shape is a sketch until a fixture carries one
```toml
[[tasks.collectors]]
name = "summary"
query = { typst = "lib.typ", function = "summarize", field = "body" }
returns = { type = "object", properties = { count = "number", files = { type = "array", items = "path" } } }
```

The function receives the task object that `mt eval --json` prints, or the
field `field` names, such as `body` or an `x-<ns>` slot. A pack's collector
resolves `typst` from the pack's own directory. The module must exist and
export the function when the config loads. An eval error, a `panic()` or a
value that does not match `returns` is a `Collector` violation at
`derived.<name>`, which `mt check` reports and `mt eval` prints.

An ast-grep query matches code structure through the same query engine an estimate
uses:

#raw(
  render-slices(
    rule-slices,
    (
      ("ast-grep", "the collector and the rule that reads it"),
      ("ast-grep-source", "the @source set both read"),
    ),
    comment: "#",
  ),
  lang: "toml",
  block: true,
)

`language` is `rust` or its alias `rs` in this version, and a query reads only
`.rs` files. `pattern` is an
#link("https://ast-grep.github.io/guide/pattern-syntax.html")[ast-grep pattern],
and `glob` is optional, a glob or a path-set name that narrows the files the
query reads. Without one, it reads every file of that language git lists. Each
matching file contributes its path once. A rule then reads
`count_paths(derived.callers, "@source")` over a file count as it does for any
path list. Paths are relative
to the repository root, as `changed()` reads them, and the walk needs a git
working tree. Outside one, `mt check` reports the collector problem and names
`git init` as the fix. A bad pattern fails as a config error. So does an
unknown language, a bad glob, or a `returns` other than
`{ type = "array", items = "path" }`.

`returns` is a type expression. The atoms are `boolean`, `integer`, `number`,
`string`, `path` and `date`. `path` and `date` are bare-string shorthands:
`type = "path"` and `type = "date"`. Inside a `type` array, write `"string"` and
set `format`, as in `{ type = ["string", "null"], format = "path" }`. A list
spells `{ type = "array", items = "path" }`, and a record spells
`{ type = "object", properties = … }`. A regex query returns a list of `string`
or of `path`, and an ast-grep query returns a list of `path`. A task the `when`
excludes has no field at all.

Collectors merge by name across layers and packs, exactly as rules do, and
`disable` drops one by name. Two collectors with the same name in one source
are a config error. #link(u("/cli/config/"))[`mt config show --resolved`] prints
each one's `query` and `returns` type, and `mt config show --origin` names the
layer or pack it came from. A Typst collector specifies its module and function.
An ast-grep collector specifies its language, pattern and optional glob.

`mindtape:budget` includes a `changes` collector over a task's Changes section,
and its rules read `count_paths(derived.changes, "@source")`. A project that
sizes work that way sets `[tasks.estimate] required = false`. An estimate
stays optional, and #link(u("/split-oversized-tasks/"))[Split oversized tasks]
shows the rule.

= Task file names

`[tasks.naming] stem` is the pattern `mt add` and `mt recur` use to name a
new task file, such as `stem = "{slug}.task-{yy}{mm}{dd}"`. If it's unset,
`mt add` names the file `{slug}` and `mt recur` names a spawned occurrence
`{slug}-{date}`.

#table(
  columns: 2,
  table.header([Macro], [Expands to]),
  [`{slug}`], [The title, slugified.],
  [`{date}`],
  [Today's date, or the occurrence's date for `mt recur`, as `YYYY-MM-DD`.],

  [`{date:FMT}`],
  [The same date in the format `FMT`, built from the tokens below. Other characters pass through, so `{date:YYYY}` expands to `2026` and `{date:%Y}` to `%Y`.],

  [`{yy}`, `{mm}`, `{dd}`], [Two-digit year, month and day.],
  [`{n}`, `{n:0N}`],
  [The occurrence number, bare or zero-padded to `N` digits.],

  [`{<field>}`],
  [The value `mt add` reads for a field your config declares, such as `{x-kind}` or `{x-team}`.],
)

A name the config doesn't declare draws a refusal that lists every name a
template may use. A list field and a record field take more than one value, and
a template can't use either.

A `{date:FMT}` format reads these tokens, longest first:

#table(
  columns: 2,
  table.header([Token], [Expands to]),
  ..json("../generated/date-tokens.json")
    .tokens
    .map(t => (
      raw(t.token),
      [#upper(t.expands_to.first())#t.expands_to.slice(1).],
    ))
    .flatten(),
)

`[tasks.naming] dedup` decides what `mt add` does if the file already exists.
`fail` stops before writing. `skip` leaves the file alone, exits 0 and reports
the existing path. `add-suffix` appends `-2`, `-3` and so on until the name is
free. If `dedup` is unset, it's `fail` when `stem` is unset and `add-suffix`
when it's set. `mt add --dedup` overrides it for one run.

= Extension fields

A task may write an `x-<ns>` name only when `[tasks.fields.x-<ns>]` declares
it, or `[tasks.retired] fields` lists it. An undeclared name fails the load
with `undeclared x-field: x-team; declare it in [tasks.fields.x-team]`, and
every reader refuses it too: a filter, a sort, a column and `mt set` read only
a declared field.

Declare a project's own field in `[tasks.fields.x-<ns>]` before a task writes
it. The table gives the value its type and constraints, and `mt` checks a
written value against it. There, `enum` and `required` work as they do on a
core field. A `values-when` filter limits the check to the
tasks it matches, such as `"!terminal"` to leave closed tasks alone. `noun` is
the word a refusal uses for one of the `enum` values. Set `noun = "machine"`
and a bad value reads "`alpa` is not an allowed machine". `examples` lists the
values `mt add` shows in a required field's slot, and the first one fills it.
`default` is the value that slot fills in when the template and the caller both
leave the field empty. `env` names the environment variable that slot reads
when the caller doesn't set a value, such as `MINDTAPE_PRINCIPAL`, and the
fill note references the table and the variable. An optional field has no slot, so
`env` has no effect there. A declared field takes one string unless its `type`
says otherwise. `type` is a JSON Schema, the same one a collector's `returns` spells:
`"number"`, `{ type = "array", items = "string" }` for a list, or
`{ type = "object", properties = { effect = "string" }, required = ["effect"] }`
for a record. `mt check` refuses a value of the wrong type, and a value that
misses a constraint the schema spells, such as `minimum`, `enum` or `pattern`.
A value that takes one of two or more shapes is a union. `oneOf` or `anyOf` lists
the branches, and each branch is a schema of its own:

#raw(
  render-slices(
    union-slice,
    (("union", "the union spelling"),),
    comment: "#",
  ),
  lang: "toml",
  block: true,
)

`mt` reads one branch of each kind. `field` follows the record branch,
`parse_text` follows the scalar branch, and `is_scalar` answers false. A union
with two scalar branches or two record branches fails the load, and the refusal
specifies the second branch.

A `type` may also point at another schema file. `{ "$ref" = "schemas/x-points.json" }`
reads that file, and the schema it holds sets the field's shape and its
constraints. The path resolves against the directory of the config file that
declared the field, which puts `schemas/x-points.json` beside that config. A
`$ref` inside a referenced file resolves against that file's own directory.

`enum` lists the values a field takes. For a list, write it inside `items`, as
in `items = { type = "string", enum = ["web-1", "web-2"] }`, and each element
meets it. Beside `items`, `enum` constrains the entire list, as JSON Schema
reads it: the list must equal one of the listed values. `mt add` offers a
required one as a #link(u("/templates/"))[slot]. A
#link(u("/filters/"))[filter] reads the value only while the field stays
declared.

An `enum` may read a dictionary. Write `@dicts.<name>` as an entry, and `mt`
expands it to the values of `[dicts.<name>]` at config load. `mt config show
--resolved` keeps the reference on the `enum` line and prints the expanded list
on a `values` line beside it. The view derives `values`, and the config writes
`enum`. A literal beside a reference keeps its place, and two references union
their values in order and drop repeats. `[tasks.tags] allowed` takes the same
reference. An unknown name lists the known dictionaries and suggests the
nearest one, and `mt` refuses a bare `@<name>` with a hint to the canonical
spelling.

A record's leaf takes its rule from a schema keyword. `additionalProperties`
decides what a record does with a key it doesn't declare. Three levels answer in
turn: the field's `type` when it writes the keyword, else
`[tasks.schema] additional-properties`, else `false`. `true` opens the record to
any key, `false` closes it, and a shape gives every undeclared key that shape. A
`properties` entry overrides the shape for one key. A refusal about a leaf spells
out that leaf's path, such as `x-goals.product.effect`, and an `enum` miss offers
the nearest allowed value. A refusal about the whole value stops at the field
name.

A declared field is also a column name: `--columns x-machine` accepts it, and
so does a view's `columns` and an `[[ls.rules]]` `columns` override. A dotted
path into a record needs its key quoted in `[ls.columns]`, because an
unquoted dotted key nests tables instead of naming one column:

// docs:hand-typed the quoted spelling is the point; no fixture carries a dotted column yet
```toml
[ls.columns."x-goals.product.readable-tasks.effect"]
label = "GOAL"
when = "nonempty()"
```

The `when` decides whether a column renders, not whether it exists: name the
column in `--columns`, `[ls] columns-order`, a view's `columns` or an
`[[ls.rules]]` `columns` as well, or a bare `mt ls` doesn't show it.

The `label` sets the column's header, in place of the shortest suffix of its
key. #link(u("/cli/ls/#columns"))[`mt ls`] says how a header resolves, and
which labels config load refuses.

`examples/own-kind/` declares its own `x-kind` field with the values
`feature` and `chore`. It shows every reader: `mt add` asks for the value, a
view filters on it, a `[[commits.rules]]` entry reads it through `staged(...)`,
and `[tasks.naming]` writes it into the file name.

= Retired fields

An `x-` name is a declaration, not a free namespace: declare it here, or
retire it. `[tasks.retired] fields` lists field names a project stopped using. A terminal
task that still writes one keeps its file as written: `mt` drops the value from
the task it builds, so a listing, an emit and a rule never see it. An open task
that writes one fails, with a hint to the `x-` spelling that replaces it, and
`mt add` refuses a template or a `--set` that writes one. The list cannot name
a core field or a field `[tasks.fields]` declares. The 0.6.0 prelude drops the
old core `kind`, so a project that keeps a terminal task filed against 0.5.0
lists `"kind"` here: the task loads and the loader drops the value, while an
open task that still writes it fails with the `x-kind` hint.
