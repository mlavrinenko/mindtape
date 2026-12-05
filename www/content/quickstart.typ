#import "../utils/page.typ": page
#import "../utils/ui.typ": callout, terminal
#import "../utils/site.typ": REPO, mindtape, u
#import "../utils/release.typ": cli-crate, release-targets
#import "../utils/slices.typ": checked-slices, render-slices
#import "../generated/just.typ" as just

#let meta = (
  route: "/quickstart/",
  label: "Quickstart",
  title: "Quickstart",
  summary: "Install "
    + mindtape
    + ", make a project, and file, list and finish your first tasks.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

// Every prelude version the binary evaluates, off `PRELUDE_SUPPORTED` in
// crates/mindtape/src/loader/embedded.rs.
#let versions = (
  json("../generated/cli.json")
    .prelude_supported
    .map(v => raw(v))
    .join(", ", last: " and ")
)

#let slices = checked-slices(
  json("../generated/quickstart-config.json"),
  "quickstart-config",
  ("local-packages",),
)

// Every transcript below comes from one session that www/generate-quickstart.sh
// runs in an empty directory, in the order this page shows it.

= Install

Install the CLI crate from crates.io:

#raw("cargo install " + cli-crate, lang: "sh", block: true)

Each tagged release also includes a binary for #release-targets.len() platforms.
Grab yours from the #link(REPO + "/releases")[Releases page]:

#list(..release-targets.map(t => raw(t.artifact)))

Or run it from the flake without installing:

#raw(
  "nix run " + REPO.replace("https://github.com/", "github:") + " -- --help",
  lang: "sh",
  block: true,
)

Or take #mindtape's own flake as an input. It adds four nodes to your
`flake.lock` and nothing else, since its dev tooling sits in a lock of its own:

#raw(read("../generated/nix-adopter-flake.nix"), lang: "nix", block: true)

Or build it from source with a Rust toolchain. Cargo writes the binary to
`target/release/mt`:

#raw(
  "git clone "
    + REPO
    + ".git\ncd "
    + REPO.split("/").last()
    + " && cargo build --release",
  lang: "sh",
  block: true,
)

= Set up the environment

Task files import a Typst prelude. `mt` has its own copy, so a CI runner
or a fresh clone doesn't need setup. Your editor and `typst` look for the prelude
on the machine, and `mt install` puts it there. Run it once per machine:

#terminal("qs-install")

`mt install` also prints a line that turns on Tab completion. Paste it into
your shell's startup file, and Tab completes task names, statuses and
#link(u("/named-sets/#views"))[views] for the project you're in.

Open a task in an editor that runs
#link("https://myriad-dreamin.github.io/tinymist/")[tinymist], the Typst
language server, and it finds the installed prelude, completes the `task`
fields and flags a misspelled one. #link(u("/task-files/#the-import"))[Task files]
explains the `@local` import.

Then set up a project, once per repository:

#terminal("qs-init")

Plain `mt init` asks a few questions first. `--no-input` skips them and writes
the default preset, `flow`. `mt init --list-presets` lists the others. The
#link(u("/cli/init/"))[`mt init` page] covers the questions and the presets,
and #link(u("/config/"))[Configuration] covers what the file can contain.

= File your first task

A task is a plain text file, so you can write one in any editor. Or let
`mt add` fill in a template for you. The default template has only a title
slot:

#terminal("qs-add")

`mt add` wrote this file:

#raw(read("../generated/qs-written.typ"), lang: "typ", block: true)

#link(u("/task-files/"))[Task files] walks through each line.
#link(u("/templates/"))[Templates & slots] covers editor mode, named templates
and templates with more than a title. Each value a template takes is a slot.

= List and query

`mt ls` shows your open tasks. It hides done and cancelled ones, and any task
whose `start` date is still in the future:

#terminal("qs-ls")

Pass a filter expression to narrow the list:

#terminal("qs-filter")

#link(u("/filters/"))[Filters] covers the language: tags, dates, dependency
state and text search. The #link(u("/cli/ls/"))[`mt ls` page] covers the
listing itself: which columns show, the `file` column, hyperlinks and the
formats for other programs. To search by text, use
#link(u("/cli/find/"))[`mt find`].

= Change status

Your project's config sets which statuses exist and allows which transitions
between them. It is all in `.mindtape/config.toml`. Each status is also a
command that sets the status and stamps today's date. The `flow` preset won't
let you jump from proposed straight to done:

#terminal("qs-refused")

Start the task, then finish it:

#terminal("qs-flip")

`mt done x` is short for `mt flip done x`.
#link(u("/statuses/"))[Statuses] covers the transitions and the notes a
status can require. The #link(u("/cli/"))[CLI reference] lists every command.

= Validate

`mt check` validates every task against the project's config:

#terminal("qs-check")

It reports any violation and exits non-zero, so you can run it from a
pre-commit hook or CI. The #link(u("/cli/check/"))[`mt check` page] lists
what it checks, and #link(u("/rules/"))[Rules] covers the checks you add
yourself.

#callout("note")[
  #link(u("/concepts/"))[Concepts] explains why a task is a file and how `mt`
  reads them.
]

For more than one repo, #link(u("/read-many-projects/"))[Read many projects]
shows how one `mt @name` reads them all.

= Start a session in #mindtape's repository

A `just` recipe belongs to the repository that writes it, not to `mt`, which
installs into projects that have no `Justfile`. #mindtape's own repository
starts a session with #just.session-orient(): four `mt` calls, one screen.

It reads the project's shape from `mt config show --json --resolved` through
`contrib/jq/reports/essentials.jq`, so the roots and statuses are the config's
own. Then it prints the open count, the templates `mt add` offers, and the
commands the config runs and `mt allow --status` lists. Only the listing reads
the task files. A project can write the same recipe from those four commands.

= Local Typst packages

A task file imports the DSL as `@local/mindtape`, and Typst resolves a
`@local` package from one directory per machine. `mt install` fills that
directory with every prelude version `mt` reads, and `mt`, `typst` and
tinymist all read it. This `mt` reads #versions, and the binary holds a copy
of each. A task file then loads even where the directory has none of them. `mt`
refuses an import at any other version at load, with the supported set and the
hint that fits.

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

`mt install` still writes every supported version to the machine directory,
which your editor's language server, `typst compile` and every project without
an entry read. `mt fix` never edits a project-local pin, and reports an import
unfixable when the pin declares the same unsupported version, because
rewriting it would change which prelude the project reads.
