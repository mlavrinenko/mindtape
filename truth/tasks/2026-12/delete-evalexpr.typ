#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Delete evalexpr",
  x-kind: "refactor",
  x-priority: (
    impact: 4,
    confidence: 0.95,
    ease: 9,
  ),
  x-difficulty: 1,
  tags: ("mt", "stateless"),
  x-assignee: "agent",
  status: proposed(2026, 12, 11),
  links: depends-on(
    "rewrite-the-filters-page-for-typst.typ",
    "run-the-ls-conditions-on-typst.typ",
    "read-display-when-as-typst.typ",
    "read-a-commit-as-a-typst-record.typ",
    "score-a-formula-in-typst.typ",
    "filter-board-columns-through-typst.typ",
    "rewrite-the-condition-and-commit-docs-for-typst.typ",
  ),
)
== AS-IS

The crate `evalexpr` still sits in the dependency list after every surface moved.

+ Run `grep -r evalexpr crates/`. The dependency, the mutation-test config and a handful of helpers remain.
+ Run `cargo tree -p mindtape`. Every build compiles the crate.
+ 🔴 A reader cannot tell which parts of `filter/` are the engine and which are history.

== TO-BE

- 🟢 `evalexpr` leaves `crates/mindtape/Cargo.toml`, `Cargo.lock` and `.config/mutants.toml`.
- 🟢 `crates/mindtape/src/filter/` holds only what the prelude still reads: the bindings, the git and clock readers and the diagnostics.
- 🟢 No doc, schema or `www/utils` note mentions the old language.

```console
$ cargo tree -p mindtape | grep -c evalexpr
0
```

== Changes

- `crates/mindtape/Cargo.toml` and `Cargo.lock`: the dependency and its lock entry.
- `.config/mutants.toml`: the filter operators the mutation run skips.
- `crates/mindtape/src/filter/`: delete every module the swap left behind, keeping the prelude and its readers.
- `www/utils/filter-function-notes.typ`: the last note for a word the binary does not have.

== Out of scope

- The `--sort` registry and the `ready` collector: both are decisions of their own.
- No deprecation window. The config load refuses the old spelling.

== Dogfood

A fresh `cargo build` of this repo is the proof the engine has one dependency fewer.

== Goals

+ #Helps(maintainer, to: break-rather-than-hoard)[because the old language leaves the tree instead of living beside the new one].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
