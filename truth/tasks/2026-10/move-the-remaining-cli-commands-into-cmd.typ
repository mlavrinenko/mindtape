#import "@local/mindtape:0.3.0": *
#import "/truth/lib.typ": *

#show: task.with(
  title: "Move the remaining CLI commands into cmd",
  priority: ice(
    impact: 5,
    confidence: 0.8,
    ease: 6,
  ),
  difficulty: 2,
  x-kind: "refactor",
  tags: ("tooling",),
  estimate: (src-files: 62),
  x-goals: (
    product: (
      readable-tasks: neutral,
      implementable-tasks: neutral,
      enforced-practice: neutral,
      cheap-adoption: neutral,
      typst-over-markdown: neutral,
      plain-files: neutral,
    ),
    process: (
      sound-codebase: helps[the module path gives the file's name, and the area's internals can go private to its folder],
      docs-match-code: neutral,
    ),
  ),
  assignee: "agent",
  status: done(2026, 10, 7),
  links: depends-on("move-the-filter-language-into-a-filter-folder.typ")
    + related(
      "organize-each-crates-source-as-one-folder-per-area-with-a-mod-rs.typ",
    )[carries out its layout],
)

== AS-IS

+ Run `ls crates/*/src`.
+ 🔴 `link_*.rs`, `ls*.rs` + `ls_interactive/`, `find.rs`, `recur*.rs`, `rm*.rs`, `graph*.rs`, `install*.rs`, `import.rs` + `import/`, `config_cmd.rs`, `eval.rs`, `go.rs`, `mv.rs`, `preset_cmd.rs`, `review.rs`, `set.rs`, `views.rs`, `worktrees.rs` sit flat at the crate root, so the module path does not mirror the file and nothing marks the area's internals.

== TO-BE

- 🟢 `crates/mindtape-cli/src/cmd/`: `link/`, `ls/` (with `interactive/`), `recur/`, `rm/`, `graph/`, `install/`, `import/`, and `config.rs`, `eval.rs`, `find.rs`, `go.rs`, `mv.rs`, `preset.rs`, `review.rs`, `set.rs`, `views.rs`, `worktrees.rs`.
- 🟢 Each moved file's tests move beside it (`x_tests.rs`). A `mod.rs` loads a plain `mod tests;` from `tests.rs`.
- 🟢 `mod.rs` opens with a `//!` map of the folder's files.
- 🟢 `just check` passes. The commit is moves plus path edits, so `git log --follow` traces every file.

== Changes

- The moved files: `git mv`, then `mod`/`use`/`#[path]`/doc-link paths. A cross-folder caller gets `pub(crate)`, never an alias at the old path.
- `outdatty.yaml`, `crap-baseline.json` (`just crap-baseline`) and every comment or doc that cites a moved path.
- `outdatty.yaml`'s CLI command list becomes `crates/mindtape-cli/src/cmd/**`.

== Out of scope

- Renames beyond dropping the folder's prefix.
- Tightening visibility past what compiles. A later sweep owns that.
- Done tasks citing old paths: they are history.

== Dogfood

`ls` of the crate's `src/` shows the area as one folder.
