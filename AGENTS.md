<!-- Generated from docs/src/agents.typ by `just docs md`. Do not edit; edit the source. -->

# Mindtape: AI Agent Context

@CONTRIBUTING.md says how work happens here. This file says what Mindtape is and where its parts live.

## Overview

Mindtape is a file-based task tracker. Each task is one Typst file (`#show: task.with(...)`), named by its stem. `mt` evaluates the task files under its roots through the Typst compiler crates, with no daemon or database. A content-hash cache in `.mindtape/cache/` skips unchanged files.

## Naming

A user-facing name is a design decision. Bring a new key, flag, command, status, tag or field to the product owner with alternatives and a recommendation before you write it.

## Goals

- Tasks read at a glance: Anyone opening an open task file can say within 30 seconds what is broken, why it matters, and how it should work instead.
- Tasks guide the implementer: An implementer in a fresh session, given only the task file, lands the change without asking where to start or what done looks like.
- A project's rules run at the write: `mt add` and `mt flip` refuse what a rule rejects. A git-reading rule reports `skipped`.
- A project defines its own work: A project decides what a task looks like, what its fields mean and how work happens. It can build every practice we ship with the same public tools we use. Show how in config or Typst. If it cannot, the engine lacks a primitive.
- Best practice adopts in one line: A repo takes the flagship’s practice with one config line, overrides what it disagrees with, and gets later fixes without copying.
- Typst beats Markdown with frontmatter: A field, slot or marker reaches a rule as a value, never by parsing prose. A collector may derive one; a rule reads the value. Prose rules may match markup and headings, but none re-derives a field. A misspelled helper is a compile error.
- Plain files, no infrastructure: `mt` binary is the whole setup: no daemon, no database, no index, and nothing outside the repo to lose.
- The CLI explains itself: A newcomer in a fresh session, given a project and `mt` but no external documentation, can list, file and flip a task, and every refusal names the command that fixes it.
- Changes stay safe: A change that breaks documented behavior fails `just check` before it can be committed, and every file fits its size cap.
- Docs match the code: Every doc claim about the CLI, the config or the task DSL is generated from its source, or fails a gate once the two drift.
- Break rather than hoard: Before 1.0, a clean core beats an old file: a rename updates every caller, an open task migrates, and only a terminal task keeps the old spelling, through `[tasks.retired]`.

## Repo map

- `lib/prelude.typ`: the `@local/mindtape` package, which defines the task DSL.
- `crates/mindtape/src/loader/preludes/`: a snapshot of each prelude version the binary reads, `0.2.0` through `0.7.0`.
- `truth/tasks/`: Mindtape’s own backlog, a folder per month plus a `swept/` inbox, read with the in-tree `lib/`.
- `truth/*.typ`: the goals above, the goal DSL and the names a task writes.
- `www/content/*.typ` and `docs/src/*.typ`: the docs site and the sources of README.md, CONTRIBUTING.md, SKILL.md and the deep dives.
- `skills/mindtape/`: the agent skill for driving `mt`, with references and evals.
- `examples/`: one fixture per page. `api-service` a sample backlog, `minimal` the smallest config, `dsl` the task quoted on the DSL page, `nix-adopter` a flake with `mt` in its dev shell.

Before writing about a feature, read its `www/content/` page: `dsl.typ` for task fields, edge kinds and `recur`, `templates.typ` for `mt add` and slots, then the other feature pages.

## Workspace

The workspace has a virtual root manifest and two crates:

- `crates/mindtape`: the domain library: config, task model, filter language, validation and project loader, which speconaut depends on.
- `crates/mindtape-cli`: the thin `mt` binary, on clap.

The Typst plumbing comes from seven crates.io dependencies pinned in `Cargo.lock`. Every task field passes through `HVal` from `typst_world::value`.

- `artifact-gate`: the rule engine behind `mt check`’s body header rules.
- `swhid-mint`: mints the SWHID a tombstone records.
- `typst-cleanup`: the shared removal skeleton: referrers, the delete plan and the apply.
- `typst-cst`: reads a file’s heading tree by parsing, without evaluating.
- `typst-edit`: rewrites a file in place at known spans.
- `typst-harvest`: evaluates a file and collects the data it marks for export.
- `typst-world`: the eval-only Typst World the others share.

## Architecture

- Typst runs eval-only through `typst-eval`: Mindtape never lays out a document, and a filter expression is Typst evaluated against the task record.
- `clap` for the CLI, `serde` and `toml` for config, `serde_json` and `csv` for output, and a table renderer in `crates/mindtape-cli/src/render/`.

`schema/output/` holds the schema of every `--json` output, generated from the Rust types. When an output changes shape, bump its version and run `mt schema --write`. The gates run `mt schema --check`.

## Task definition language (lib/prelude.typ)

Use `mt add`, `mt link` and `mt flip`. See `mt templates` and `mt add -t ux-change --describe`. The owner approves behavior through a fenced diff under `TO-BE`, not a plan. Link the work with `implements`, not `parent` (splits only). Use `dx-change` for the harness and `implementation-change` for work, including a standalone `fix` to restore agreed behavior. Rate goals only on the first two forms. Run `mt check`.
