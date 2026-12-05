#import "../utils/page.typ": page
#import "../utils/ui.typ": callout, terminal
#import "../utils/site.typ": CLI_GROUPS, u
#import "../utils/readtime.typ": skim
#import "../generated/just.typ" as just
#import "../utils/cli-ref.typ": (
  CLI, cli-gate, cli-group, render-after-help, render-globals,
)

#let meta = (
  route: "/cli/",
  label: "CLI reference",
  title: "CLI reference",
  summary: "Every `mt` command by group, each linking to its page of flags, notes and generated transcripts.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

Your task files are plain text, and you can edit them in any editor. `mt`
does the fiddly parts for you: it stamps status dates, writes link paths,
fills template slots and checks every task. Each command prints its result, and
its exit code reports whether it succeeded.

The build generates these pages from the binary: the commands and flags come
from `mt`'s own argument parser (#link(u("/agents/"))[`mt _cli --json`]).
Each example is a command the build ran in a terminal, most of them in
`examples/api-service`, a sample backend project's backlog, so what you see is
what that run printed.

#terminal("version")

// The command tree, read from the binary. cli-notes.typ adds prose and
// examples. cli-gate fails the build when a command has no group or a note
// names no command, so a new command cannot go missing from this index.
#cli-gate(CLI, CLI_GROUPS)

#skim[
  `mt --help` ends on these lines:

  #render-after-help(CLI)
]

= Hints

Every refusal ends on a hint that states what to do next, and the command it
gives is one `mt` provides: `mt check`, `mt flip`, `mt allow`. The hint never
gives a `just` recipe from this repository's own `Justfile`, because `mt`
installs into projects that have no `Justfile`. There, #just.check() fails
before it can fix anything.

#just.lint-no-just-in-output() holds that rule over the strings the binary
prints, and points at the file and line of a hint that breaks it.
`tests/it/cli_text_e2e.rs` holds the reflected help text to the same rule. A
doc comment may mention a recipe: a reader of the source is in this
repository, and a user of the binary never sees the comment.

= Global flags

Every command takes these flags:

#render-globals(CLI)

== Paths

`mt` shows you each path in your platform's own separator, `\` on Windows and
`/` everywhere else. That's the `file` column, `--format path`, the location an
error names, and every path in a message, so you can paste any of them
straight into your shell.

A path a program reads uses `/` on every platform. That's the `file` field of
`--json` and `--format csv`, the `file` and `place` of `mt check --json`, and
every link `mt` writes into a task. A script reads the same output on every
machine, and a task file has the same paths in every checkout.

`--path-separator` picks the separator of the paths shown to you, as it does
in ripgrep and fd. What a program reads keeps its `/`.

#terminal("path-separator")

= Files

#cli-group(CLI, CLI_GROUPS, "Files")

= Fields

#cli-group(CLI, CLI_GROUPS, "Fields")

= Listing

#cli-group(CLI, CLI_GROUPS, "Listing")

= Graph

#cli-group(CLI, CLI_GROUPS, "Graph")

= Links

#cli-group(CLI, CLI_GROUPS, "Links")

= Status

#cli-group(CLI, CLI_GROUPS, "Status")

= Recurring tasks

#cli-group(CLI, CLI_GROUPS, "Recurring tasks")

= Validate and inspect config

#cli-group(CLI, CLI_GROUPS, "Validate & inspect config")

= Retire

#cli-group(CLI, CLI_GROUPS, "Retire")

= Setup

These commands write the files that #link(u("/quickstart/"))[Quickstart],
#link(u("/config/"))[Configuration] and #link(u("/agents/"))[For AI agents]
describe.

#cli-group(CLI, CLI_GROUPS, "Setup")

#callout("note")[
  If a script or an agent drives `mt`, #link(u("/agents/"))[For AI agents]
  collects the JSON output, exit codes and environment variables it reads.
]
