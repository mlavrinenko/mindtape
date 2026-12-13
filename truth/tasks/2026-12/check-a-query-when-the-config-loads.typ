#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Check a query when the config loads",
  x-kind: "refactor",
  x-priority: (
    impact: 4,
    confidence: 0.9,
    ease: 6,
  ),
  x-difficulty: 3,
  tags: ("mt", "stateless"),
  x-assignee: "agent",
  status: proposed(2026, 12, 11),
  links: depends-on(
    "retire-the-helper-words-for-their-typst-spelling.typ",
  ),
)
== AS-IS

A dry run over one task catches a bad expression, and four hand-written scanners answer what a query reads.

+ Run `mt ls 'stauts == "done"'`. `filter/problems.rs` dry-runs the tree against a default task and reports one violation per task.
+ `Filter::names`, `check_declared`, `check_statuses` and `view_refs` each walk the tree, and `mt _cli --json` answers the docs from `filter::functions()`.
+ 🔴 A name Typst would reject compiles fine here. A typo reaches every task before anyone sees one error.

== TO-BE

- 🟢 Config load compiles every stored filter-dialect expression once, with the bindings its surface provides. An unknown name, a wrong type and a syntax error each become one error that carries the key, the line and the column.
- 🟢 `names()` and `check_declared` go: the compile answers both. `view_refs()` reads the compiled source for `in_view` and `@` so a view cycle still fails at load.
- 🟢 `names_term` reads the binding list, so a CLI word that matches a filter never reads as a task reference.
- 🟢 `mt _cli --json` keeps its vocabulary: the binding list plus the prelude's three functions, generated from the same source the docs read.
- 🟢 `param("name")` still rewrites text before the compile. A rewritten name that lands wrong reports its own column.

```console
$ mt ls 'stauts == "done"'
error: unknown variable: stauts
  --> your filter, line 1, column 1
hint: did you mean status?
```

== Changes

- `crates/mindtape/src/filter/problems.rs`: one compile per stored source, replacing the dry run over a default task.
- `crates/mindtape/src/filter/mod.rs`: `names`, `check_declared` and `check_statuses` delegate to the compiled wrapper.
- `crates/mindtape/src/config/semantic.rs` and `crates/mindtape-cli/src/cli/tree_json.rs`: the load-time errors and the docs' vocabulary come from the same list.
- `crates/mindtape/src/config/add_hooks.rs`: `names_in` and `calls_in` read the compiled wrapper rather than the old tree.
- `crates/mindtape-cli/src/diag/filter_diag.rs`: one renderer for `ExprError`, with the line and column and the hint.

== Out of scope

- The other surfaces' load checks: their own tasks.
- A compatibility shim that accepts the old spelling.

== Dogfood

`mt check` on this repo must still be one pass and one error per bad key, with no per-task noise.

== Goals

+ #Helps(adopter, to: explain-itself)[because one error carries the key, the line and the column before a task runs].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
