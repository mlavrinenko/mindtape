#import "../utils/page.typ": page
#import "../utils/ui.typ": callout, terminal
#import "../utils/site.typ": u
#import "../utils/slices.typ": checked-slices, render-slices

#let meta = (
  route: "/import-export/",
  label: "Import & export",
  title: "Import & export",
  summary: "How to bring tasks in from another tracker with `mt import` and `jq`, and take them out with `mt ls '' --json`.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

#let slices = checked-slices(
  json("../generated/import-export-config.json"),
  "import-export-config",
  ("emit-imports",),
)
#let adapters = checked-slices(
  json("../generated/import-adapters-config.json"),
  "import-adapters-config",
  ("taskwarrior-map", "github-map", "todotxt-map"),
)

`mt import` moves tasks from another tracker: it reads tasks as JSON in the
#link(u("/schema/"))[canonical schema] and writes one `.typ` file for each.
`mt ls '' --json` prints every task in the same schema. A `jq` program turns another tracker's export into that schema, or
the schema into another tracker's format. The recipes below run in the docs build,
so each output on this page is what the command printed.

= Import

`mt import` reads a file, or standard input if you don't give one. It checks
each record against this project's config: the
#link(u("/statuses/"))[status legend], the priority scale, the values of
declared fields such as `x-kind`, and the allowed tags. It checks the batch as
one set, so records that link to each other resolve. `mt import` reports a
record that fails and doesn't write it. The rest still land.

The report on standard error names each record, `filed` or `skipped`, with the
reason for a skip and each change made to fit the config: `mapped`,
`defaulted`, `dropped` or `violated`. `mt import` writes the records that pass,
prints the report, then exits 1 if it skipped any record, so a script can tell
a partial import from a whole one.

If the source's status names differ from your legend, `--map old=new` renames
a status before the check. `--dry-run` checks the batch and doesn't write. Its
report says `would file` and ends with `dry run: nothing written`. The
#link(u("/cli/import/"))[`mt import` page] lists every flag.

The adapters in `contrib/jq/import/` read only the tracker's own export, not your
config. They emit the status names of the legend `mt init` writes by default:
`proposed`, `done` and `cancelled`. If your legend differs, add `--map` to
`mt import`, such as `--map proposed=todo`.

== From Taskwarrior

`task export > taskwarrior.json` saves Taskwarrior's tasks.
`contrib/jq/import/taskwarrior.jq` reshapes them:

#terminal("import-taskwarrior")

The map the adapter applies:

#raw(
  render-slices(adapters, (
    ("taskwarrior-map", "status and priority, the two closed vocabularies"),
  )),
  lang: "jq",
  block: true,
)

Any other status, such as `recurring` or `waiting`, passes through unchanged.
If your legend lacks it, `mt import` skips that task and says so, unless you add
`--map`, such as `--map waiting=proposed`. The `project` and the tags become
tags. The description becomes the title, and also the body under a `Summary`
heading. The UUID, urgency, annotations and dependencies go into the `x-tw`
field.

== From GitHub Issues

`gh issue list --state all --json number,title,body,state,labels,assignees,createdAt,url > issues.json`
saves a repository's issues. `gh` fetches 30 unless you pass `--limit`.
`contrib/jq/import/github.jq` reshapes them:

#terminal("import-github")

The map the adapter applies:

#raw(
  render-slices(adapters, (("github-map", "the two issue states"),)),
  lang: "jq",
  block: true,
)

Labels become tags, and the creation date becomes `start`. The issue number,
URL and assignees go into the `x-gh` field. `--dir tasks/github` writes the
batch to `tasks/github/`. If the project derives tags from folders, each task
gets a `github` tag.

== From todo.txt

todo.txt is one task per line, so a first `jq` pass splits the file into a
JSON array of lines. `contrib/jq/import/todo.txt.jq` reshapes the array:

#terminal("import-todotxt")

The map the adapter applies:

#raw(
  render-slices(adapters, (("todotxt-map", "the three priority letters"),)),
  lang: "jq",
  block: true,
)

A line that starts with `x ` becomes `done`, and any other line `proposed`. A
`+project` word becomes a tag and a `due:` value the due date. The title keeps
`@context` words and any other `key:value` word. The `x-todotxt` field contains
them too, with the priority letter. Adjust the patterns in the adapter to the
parts of the format your file uses.

= Round trip

An export imports back whole. `mt import` names each file from the record's
`id`, so a link to a task still resolves. A record with no `id`, like the ones
the jq adapters emit, takes its name from its title, the way `mt add` names it,
and so does an `id` containing a `/` or a `.`. Without `--dir`, `mt import`
writes a record to the folder its `file` names if that folder is under a task
root. A multi-folder export then imports back as the same folders. If another
task already uses the name, `mt import` gives it a `-2` suffix and the report
says `alpha: filed as alpha-2`. A link to it doesn't follow the rename.

This exports `examples/round-trip/`, whose four tasks use every field the
import writes:

#terminal("round-trip-export")

The empty filter `''` lists every task. Leave it out and `mt ls` applies the
project's default #link(u("/named-sets/#views"))[view], which in a new project
hides finished tasks, so their records would be missing from the file.

A new project, made by `mt init --no-input`, takes the file back:

#terminal("round-trip-import")

The docs build compares the two projects' `mt ls '' --json` output and fails
if any field differs.

= Export

There's no export command. Each task is a `.typ` file in your repository, so
git and `cp` already move them. For another tracker's format, pipe
`mt ls '' --json` through `jq`.

== To todo.txt

#terminal("export-todotxt")

The recipe drops cancelled tasks, because todo.txt has no mark for them. A
finished task starts with `x`, and a priority of 7 or more becomes `(A)`.

== To CSV

`mt ls --format csv` prints the listing's columns:

#terminal("export-csv")

For other columns, build the rows in `jq` and format them with `@csv`:

#terminal("export-csv-jq")

A priority from a framework such as `ice` is an object, which `@csv` refuses.
The recipe then takes its `score`.

== To Taskwarrior

#terminal("export-taskwarrior")

The array has the fields and date format `task export` prints. Save it to a
file and run `task import` on it. The docs build skips that step, because it
has no Taskwarrior.

#callout("tip")[
  The #link(u("/schema/"))[canonical schema] lists every field a recipe can
  read, and which of them `mt import` reads back.
]

= Emitted imports

`mt` rebuilds a task file from the model in one place, `mt import`. The header
it writes holds one `#import "<path>": *` per `[tasks] emit-imports` entry,
then the prelude import, then the blank line and the body. Each entry is a
root-absolute path to a `.typ` module in the project, so a rebuilt body that
calls a project helper still evaluates:

#raw(
  render-slices(
    slices,
    (("emit-imports", "the helper every rebuilt task imports"),),
    comment: "#",
  ),
  lang: "toml",
  block: true,
)

The `: *` wildcard brings in every name the module exports, and a wildcard
import shadows an earlier one. The prelude comes last, and its `task`, `status`
and status constructors keep their names whatever a project module exports.
`mt` refuses an entry that is not root-absolute, holds `..`, does not end in
`.typ`, or names a module the project lacks, and refuses each when the config
loads.

`mt import` never reads the imports a task file carried before, and never
writes a project helper into the body.
