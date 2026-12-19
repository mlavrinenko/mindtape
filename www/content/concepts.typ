#import "../utils/page.typ": page
#import "../utils/ui.typ": callout, terminal
#import "../utils/site.typ": mindtape, u

#let meta = (
  route: "/concepts/",
  label: "Concepts",
  title: "Concepts",
  summary: "How "
    + mindtape
    + " stores each task as a Typst file, reads the files on every command, and names and links tasks.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

// The path components no task source may sit under, off `RESERVED_COMPONENTS`
// in crates/mindtape/src/task_source.rs, which the loader compares against.
// The table below holds no name by hand.
#let reserved-rows = json(
  "../generated/reserved-components.json",
).reserved_components

// The task file is a copy of examples/api-service/tasks/add-redis-client.typ,
// and the transcripts are runs against a copy of examples/links/. Both come
// from www/generate-model.sh.

= A task is a file

Each task is one `.typ` file. The file imports the #mindtape prelude and passes
the task's fields to `task.with(...)` in a show rule. Everything below that
line is the task's body, in Typst markup. A task from
`examples/api-service/`:

#raw(read("../generated/concepts-task.typ"), lang: "typ", block: true)

`mt` reads the task sources under the roots you list in `[[tasks.roots]]`. A
root can be a backlog folder or the source tree itself, so a task can sit next
to the code it changes.
#link(u("/concepts/#which-files-count-as-tasks"))[Which files count as tasks]
says which files under a root qualify. The #link(u("/dsl/"))[Task DSL] lists
every field.

== Which files count as tasks

A task source is a regular `.typ` file under a configured `[[tasks.roots]]`
entry, outside every reserved component and template directory below. `mt`
handles a path as text: it folds `.` and `..` without touching the
filesystem. A root doesn't need a trailing slash, and whether a file is a task
depends only on its resolved path. These rules narrow that base:

// Each name carries its own marker, so `just docs::facts` reads back the row
// this table renders rather than the fact it was built from. A name the row
// drops takes its marker with it, and the gate fails.
#let reserved-cell = (
  reserved-rows
    .map(name => [#raw(name)#metadata(name)<reserved-component>])
    .join(", ")
)

#table(
  columns: (auto, 1fr),
  table.header([Rule], [Effect]),
  [`*.typ`], [The extension is case-sensitive, so `TASK.TYP` is not a task.],
  [#reserved-cell],
  [No path component may be one of them, in any ASCII case. The project's
    metadata directory never contains a task.],

  [`[templates] dirs`],
  [A file under one is a #link(u("/templates/"))[template], not a task. `mt check`
    checks it on its own, and its `task.with` call earns no warning: a template
    is what its directory is for, not a task saved in the wrong place.],

  [`exclude`],
  [A path matching a root's glob is not a task under that root. The globs are
    relative to the root, the same base `derive-tags` uses, and another root can
    still admit the path.],

  [regular file],
  [A symlink is never a task source, even one whose target is a regular `.typ`
    file, and the scan doesn't follow a directory symlink.],

  [destination],
  [`mt add`, `mt import` and `mt recur` refuse one the loader would not read
    back: a template directory, a reserved `.mindtape` or `.git` path, a symlink,
    or a new file under a Git ignore rule. They don't leave a file behind.],
)

`mt` refuses a working-tree config when it loads the config. A config whose
root is under `.mindtape` or `.git`, whose template directory contains a root
or the project root, or whose `exclude` glob does not compile, could never
yield a task.

In a Git work tree, `mt` asks Git which paths are in the working tree. That
keeps `mt ls` in step with the commit states:

#table(
  columns: (auto, 1fr),
  table.header([Path], [A task?]),
  [tracked, ignored], [Yes. An ignore pattern doesn't drop a tracked file.],
  [tracked, deleted from the working tree],
  [No. A commit state still lists it.],

  [untracked, not ignored], [Yes.],
  [untracked, ignored],
  [No. `mt` doesn't scan it, so when an ignore rule starts matching an untracked
    task file, that task leaves the listing. Its links resolve as missing, and
    the file stays where it is: `mt` doesn't delete it.],
)

An ignored task root lists only its tracked files, and the load warns once that
the root's untracked files are invisible. Unignore the root to load them.

Git's rules are the repository's `.gitignore` files, `.git/info/exclude` and
your global excludes file. The last two are machine-local, so two people can
see different tasks in one clone.

A root outside the project is working-tree only. `mt` finds its files for
`mt ls`, `mt check` and `mt fix`, and a commit state cannot list them, so
commit classification reads only paths inside the project.

Outside a Git work tree, or on a machine without `git`, `mt` walks each root
on disk with the same extension, reserved-name and template rules. The walk
skips the ignore rules and does not follow a directory symlink. Any other
Git failure stops the load with an error about the root.

`git rm --cached tasks/old.typ` drops a tracked file from the listing without
touching the file.

= Every command reads the files

There's no daemon, database or index. Each `mt` command evaluates the task
files under the roots with the Typst compiler, then applies the project's
config to what they contain. So the next command sees a saved change, whether
it came from your editor, a script, an agent or `mt` itself. Git versions the
backlog with the code, and each branch has its own tasks.

To keep this fast, `mt` reuses results in `.mindtape/cache/` for unchanged
files unless they read the clock. See #link(u("/internals/#the-cache"))[The cache].

= Identity

A task's id is its filename stem, the file name without `.typ`, so
`tasks/add-redis-client.typ` is `add-redis-client`. Every command that takes a
task takes its id, as in `mt done add-redis-client`. Set the `id:` field to
give a task a different id. `mt check` reports two tasks with the same id.

`mt ls` also shows a short hash for each task, which every command takes in
place of the name: #link(u("/columns/stem-hash/"))[The stem hash].

= Links name files

A `links:` target is the path from the linking file to the target file. A task
in the same folder is `"other.typ"`, and a task one folder over is
`"../api/other.typ"`. `id:` plays no part in it. `mt check` reports a target
that doesn't point at a task file, so if you rename a file by hand, every link
to it breaks:

#terminal("concepts-mv-by-hand")

`mt mv` refuses a self-link. Otherwise it renames the file and updates links to it. It keeps the file in its
folder, because a folder can set the task's
#link(u("/derived-tags/"))[derived tags]:

#terminal("concepts-mv")

#link(u("/links/"))[Task links] covers the link kinds and `mt link`, which
writes the path for you.

= Extension fields

An `x-<ns>` field, such as `x-team`, stores your own data, or data for a tool
built on #mindtape, such as `x-speconaut`. A project declares the name before a
task writes it, and `mt ls --json` passes a declared field through unchanged
under `extras`.
#link(u("/config/extension-fields/"))[Extension fields] covers the declaration,
the retirement and the refusal.

= Mistake handling <where-a-mistake-is-caught>

Typst stops a file before any rule runs. A misspelled field fails with
`unexpected argument: titel`, and an undeclared `x-` name fails with a hint to
its declaration. A retired field is the exception: a terminal task keeps it,
and an open task fails with a hint to its `x-` spelling
(#link(u("/config/extension-fields/#retired-fields"))[Retired fields]).

`mt check` checks everything else against the project's config: the
#link(u("/statuses/"))[status legend] and the declared fields,
required fields, links, recurrence and the type of every value. It states the
field and shows where the wrong value is, such as `tags[1]`.

= Configuration

`.mindtape/config.toml` holds only what you change.
#link(u("/config/"))[Configuration] covers merge order and each key.
