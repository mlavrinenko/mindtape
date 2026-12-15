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
  status: done(2026, 12, 14),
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

- `crates/mindtape/Cargo.toml` and `Cargo.lock`: removed `evalexpr`. `cargo tree -p mindtape | grep -c evalexpr` prints `0`.
- `crates/mindtape/src/filter/`: deleted `codegen/`, `eval.rs`, `compare.rs`, `expr.rs`, `parse_error.rs`, `record_translate.rs`, `strings.rs`, `expr_tests.rs`, the `*_old_tests.rs` suites and `record_diff_tests.rs`. `Arity` moved to `condition.rs` and `Dyn` to `record_native.rs`. Dead `dict_miss`/`DictMiss`/`NotInDict` and old-language `FilterError` variants and CLI arms went too. `strings_tests.rs` stays.
- `crates/mindtape/src/date/mod.rs`, `model/collection.rs`, `filter/context.rs`: test-only `ago_iso`/`date_part`, `text_refusal` and `Ctx::depth` removed.
- `.config/mutants.toml`, `.just/scripts/cover.sh`, `.just/crap.just`: removed the evalexpr mutation exclusion, the five-file coverage floor exemption and the old CRAP excludes.
- `www/content/*.typ`, `docs/src/agents.typ`, `docs/src/contributing/signal-sweep.typ`, `www/generate-facts*.sh`, `examples/named-sets/.mindtape/config.toml`: examples and comments rewritten to Typst. `ARCH_DEPS` drops `evalexpr`. Generated Markdown regenerated.
- `crates/mindtape/src/model/*`, `filter/prelude.rs`, `filter/record.rs`, `.just/scripts/*`, `nix/dev/vale-styles.nix`, `crates/mindtape-cli/src/cmd/find.rs`: comments and scripts describe the Typst surface.
- `crates/mindtape/src/filter/predicates_changed_tests.rs`: added the absent estimate-unit refusal and `estimate.at("lines", default: none)` regression test.
- `.config/outdatty.yaml`, `outdatty.lock`, `jscpd*` baselines: filter-docs sources updated, stale baselines pruned, current duplicate reasons written.
- As built: the Typst query is the only path. Config load still refuses old spellings. `estimate.<unit>` reads its key directly. An absent unit needs `estimate.at("unit", default: none)`.

== Out of scope

- The `--sort` registry and the `ready` collector: both are decisions of their own.
- No deprecation window. The config load refuses the old spelling.

== Dogfood

A fresh `cargo build` of this repo is the proof the engine has one dependency fewer.

== Goals

+ #Helps(maintainer, to: break-rather-than-hoard)[because the old language leaves the tree instead of living beside the new one].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
