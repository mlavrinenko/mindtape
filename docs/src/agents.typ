// Source for the repo-root AGENTS.md (CLAUDE.md is a symlink), rendered by
// docs/generate-md.sh with typlite. Every agent session loads it, so it says
// what the project is and where its parts live, and leaves how work is done to
// CONTRIBUTING.md. The task shape lives in `mt config show --resolved`, so this
// file points there instead of repeating it.
//
// Crate names come from www/generated/crate-map.json. The render fails on a
// crate with no role, an unknown dependency or a missing page.
#import "lib.typ": doc-title, fact, mindtape, num-word
#import "/truth/goals.typ": goals as product-goals
#import "/truth/process-goals.typ": goals as process-goals

// docs:slice metadata
#metadata((
  output: "AGENTS.md",
)) <mindtape-md>
// docs:end

#let crate-map = fact("crate-map")

// A docs-site page, named by its www/content/ source; `read` fails the render
// when the file is missing.
#let page-src(stem) = {
  let _ = read("/www/content/" + stem + ".typ")
  raw(stem + ".typ")
}

// A dependency named in the Architecture list; a name missing from the
// dependency graph gets a null version in crate-map.json and fails the assert.
#let dep(name) = {
  let entry = crate-map.at("arch-deps").find(d => d.name == name)
  assert(
    entry != none and entry.version != none,
    message: name + " is not a dependency",
  )
  raw(name)
}

#doc-title[#mindtape: AI Agent Context]

\@CONTRIBUTING.md says how work happens here. This file says what #mindtape is
and where its parts live.

= Overview

#mindtape is a file-based task tracker. Each task is one Typst file
(`#show: task.with(...)`), named by its stem. `mt` evaluates the task files
under its roots through the Typst compiler crates, with no daemon or database.
A content-hash cache in `.mindtape/cache/` skips unchanged files.

= Naming

A user-facing name is a design decision. Bring a new key, flag, command, status,
tag or field to the product owner with alternatives and a recommendation before
you write it.

= Goals

#for (_, goal) in product-goals [
  - #goal.title: #goal.acid-test
]
#for (_, goal) in process-goals [
  - #goal.title: #goal.acid-test
]

= Repo map

- `lib/prelude.typ`: the `@local/mindtape` package, which defines the task
  DSL.
- `crates/mindtape/src/loader/preludes/`: a snapshot of each prelude
  version the binary reads, `0.2.0` through `0.7.0`.
- `truth/tasks/`: #mindtape's own backlog, a folder per month plus a
  `swept/` inbox, read with the in-tree `lib/`.
- `truth/*.typ`: the goals above, the goal DSL and the names a task writes.
- `www/content/*.typ` and `docs/src/*.typ`: the docs site and the sources of
  README.md, CONTRIBUTING.md, SKILL.md and the deep dives.
- `skills/mindtape/`: the agent skill for driving `mt`, with references and
  evals.
- `examples/`: one fixture per page. `api-service` a sample backlog,
  `minimal` the smallest config, `dsl` the task quoted on the DSL page,
  `nix-adopter` a flake with `mt` in its dev shell.

Before writing about a feature, read its `www/content/` page: #page-src("dsl")
for task fields, edge kinds and `recur`, #page-src("templates") for `mt add` and
slots, then the other feature pages.

= Workspace

#let workspace-roles = (
  "mindtape": [the domain library: config, task model, filter language,
    validation and project loader, which speconaut depends on.],
  "mindtape-cli": [the thin `mt` binary, on clap.],
)

The workspace has a virtual root manifest and
#num-word(crate-map.at("workspace").len()) crates:

#for c in crate-map.at("workspace") [
  - #raw("crates/" + c.name): #workspace-roles.at(c.name)
]

#let substrate-roles = (
  "typst-world": [the eval-only Typst World the others share.],
  "typst-harvest": [evaluates a file and collects the data it marks for
    export.],
  "typst-cst": [reads a file's heading tree by parsing, without evaluating.],
  "typst-edit": [rewrites a file in place at known spans.],
  "typst-cleanup": [retires a tracked file with a dirty-tree guard, a
    tombstone and link rewriting.],
  "swhid-mint": [mints the SWHID a tombstone records.],
  "artifact-gate": [the rule engine behind `mt check`'s body header rules.],
)

The Typst plumbing comes from #num-word(crate-map.at("substrate").len()) crates.io
dependencies pinned in `Cargo.lock`. Every task field passes through `HVal` from
`typst_world::value`.

#for c in crate-map.at("substrate") [
  - #raw(c.name): #substrate-roles.at(c.name)
]

= Architecture

- Typst runs eval-only through #dep("typst-eval"): #mindtape never lays out a
  document.
- #dep("evalexpr") parses the filter language, and #mindtape evaluates the
  parsed tree itself.
- #dep("clap") for the CLI, #dep("serde") and #dep("toml") for config,
  #dep("serde_json") and #dep("csv") for output, and a table renderer in
  `crates/mindtape-cli/src/render/`.

`schema/output/` holds the schema of every `--json` output, generated from the
Rust types. When an output changes shape, bump its version and run
`mt schema --write`. The gates run `mt schema --check`.

= Task definition language (lib/prelude.typ)

`mt add` writes a task file, and `mt` changes it.
`mt config show --resolved` prints this repo's shape. An open task imports
`truth/prelude/2/lib.typ`, rates every goal under `== Goals` after `Dogfood`
with `#Helps`, `#Hinders` or `#Neutral`, and opens `AS-IS` with the essence on
one plain line, then the steps. Edit only the body, an `x-priority` record or
`estimate`, then run `mt check`.
