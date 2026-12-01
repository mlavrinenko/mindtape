<!-- Generated from docs/src/agents.typ by `just docs md`. Do not edit; edit the source. -->

# Mindtape: AI Agent Context

@CONTRIBUTING.md says how work happens here. This file says what Mindtape is and where to find each part. Fork parallel work with `just fork`, land with `just land`.

## Overview

Mindtape is a file-based task tracker. Each task is one Typst file (`#show: task.with(...)`), named by its stem. Every `mt` command evaluates the task files under its roots through the Typst compiler crates, with no daemon or database. A content-hash cache in `.mindtape/cache/` skips unchanged files.

## Naming

A user-facing name is a design decision, not a detail. Every key, flag, command, status, tag and field is a word a person reads and types. Bring a new one to the product owner with the alternatives and a recommendation before you write it. A name that reads narrower or wider than the behaviour it selects costs a migration to correct.

## Goals

- Tasks read at a glance: Anyone opening an open task file can say within 30 seconds what is broken, why it matters, and how it should work instead.
- Tasks guide the implementer: An implementer in a fresh session, given only the task file, lands the change without asking where to start or what done looks like.
- A project's rules run at the write: `mt add` and `mt flip` refuse what a rule rejects. A git-reading rule reports `skipped`.
- A project owns its policy: Every status, tag, rule, path and threshold is a config key, and a rule’s function is the project’s own Typst. Rust owns the vocabulary the schema spells as an enum, the canonical field names and the reserved `markers` input.
- Best practice adopts in one line: A repo takes the flagship’s practice with one config line, overrides what it disagrees with, and gets later fixes without copying.
- Typst beats Markdown with frontmatter: A field, slot or marker reaches a rule as a value, never by parsing prose. A collector may derive one; a rule reads the value. Prose rules may match markup and headings, but none re-derives a field. A misspelled helper is a compile error.
- Plain files, no infrastructure: `mt` binary is the whole setup: no daemon, no database, no index, and nothing outside the repo to lose.
- The CLI explains itself: A newcomer in a fresh session, given a project and `mt` but no external documentation, can list, file and flip a task, and every refusal names the command that fixes it.
- Changes stay safe: A change that breaks documented behavior fails `just check` before it can be committed, and every file fits its size cap.
- Docs match the code: Every doc claim about the CLI, the config or the task DSL is generated from its source, or fails a gate once the two drift.

## Repo map

- `lib/prelude.typ`: the `@local/mindtape` package, which defines the task DSL.
- `crates/mindtape/src/loader/preludes/`: a snapshot of each prelude version this binary reads, `0.2.0` through `0.5.0`.
- `truth/tasks/`: Mindtape’s own backlog, a folder per month plus a `swept/` inbox, read with the in-tree `lib/`.
- `truth/*.typ`: the goals above, the goal DSL and the names a task writes.
- `www/content/*.typ` and `docs/src/*.typ`: the docs site and the sources of README.md, AGENTS.md, CONTRIBUTING.md, SKILL.md and the deep dives.
- `skills/mindtape/`: the agent skill for driving `mt`, with references and evals.
- `examples/`: fixtures backing one docs page each. `api-service` is a sample backend backlog, `minimal` the smallest config, `dsl` the task quoted on the DSL page, and `nix-adopter` a flake that takes `mt` into its dev shell.

Before writing about a feature, read its `www/content/` page: `dsl.typ` for task fields, edge kinds and `recur`, `templates.typ` for `mt add` and slots, `hooks.typ` for hooks, `derived-tags.typ`, `priority.typ`, `filters.typ` and `config.typ`.

## Workspace

The cargo workspace has a virtual root manifest and two crates:

- `crates/mindtape`: the domain library: config, task model, filter language, validation and project loader, which speconaut and other tools depend on.
- `crates/mindtape-cli`: the thin `mt` binary, built on clap.

The Typst plumbing comes from seven crates.io dependencies at the versions `Cargo.lock` pins. `HVal`, the value every task field passes through, is `typst_world::value::HVal`.

- `artifact-gate`: the rule engine behind `mt check`’s body header rules.
- `swhid-mint`: mints the SWHID a tombstone records.
- `typst-cleanup`: retires a tracked file with a dirty-tree guard, a tombstone, and link rewriting.
- `typst-cst`: reads a file’s heading tree by parsing, without evaluating.
- `typst-edit`: rewrites a file in place at known spans.
- `typst-harvest`: evaluates a file and collects the data it marks for export.
- `typst-world`: the eval-only Typst World the others share.

## Architecture

- Typst runs eval-only through `typst-eval`: Mindtape never lays out a document.
- `evalexpr` parses the filter language, and Mindtape evaluates the parsed tree itself.
- `clap` for the CLI, `serde` and `toml` for config, `serde_json` and `csv` for output, and a hand-rolled table renderer in `crates/mindtape-cli/src/render/`.

`schema/output/` holds the committed schema of every `--json` output, generated from the Rust types. When an output’s structure changes, bump its version and run `mt schema --write`. `mt schema --check` runs in the gates.

## Task definition language (lib/prelude.typ)

`mt add` writes a task file. `mt` commands change it, as `skills/mindtape/SKILL.md` says. `mt config show --resolved` prints this repo’s shape, `mt templates` the templates. An open task imports `truth/prelude/2/lib.typ`, rates every goal under `== Goals` after `Dogfood` with `#Helps`, `#Hinders` or `#Neutral`, and opens `AS-IS` on one plain line carrying the essence, then the steps. Edit only the body, a framework priority or `estimate` by hand, then run `mt check`.
