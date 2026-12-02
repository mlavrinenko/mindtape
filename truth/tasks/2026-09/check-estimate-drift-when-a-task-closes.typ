#import "@local/mindtape:0.3.0": *

#show: task.with(
  title: "Check estimate drift when a task closes",
  x-kind: "feat",
  priority: ice(
    impact: 7,
    confidence: 0.8,
    ease: 5,
  ),
  difficulty: 6,
  tags: ("mt", "cli", "gating"),
  estimate: (files: 5),
  assignee: "agent",
  status: cancelled(
    2026,
    9,
    15,
  )[Backlog review 2026-09-15: the tree is clean at close, and the commit-time drift warning already runs without changing anything.],
  links: related(
    "record-the-artifacts-a-task-expects-to-touch.typ",
  )[the artifacts field is what this check would compare against],
)

== Summary

`check_estimate_drift` runs from exactly one place, `crates/mindtape-cli/src/check.rs:81`. The comparison between a declared file budget and the working tree happens on `mt check` and never during a flip. The `wip` to `done` flip is the one moment that comparison is complete rather than partial. Before the flip the diff is still growing, and after it the tree has already moved on. `[[on.flip]] when` sees the task as it stands before the write, so a task closing out of `wip` still matches the default `in-flight` filter `status == "wip"` at exactly that moment. The filter needs no new semantics to fire there.

== Scope

Give `[[on.flip]]` actions a built-in check alongside `run`:

```toml
[[on.flip]]
when = 'into("done")'
actions = [
  { check = "estimate-drift", gate = true, message = "the diff outgrew the declared budget" },
]
```

`check` reads the already-loaded project instead of shelling out to reload it. `gate` alone decides whether drift blocks the close or merely reports: drift is warn-only today. Without `gate` the check prints and lets the flip through.

Exclude the task root from the count at flip time. `mt flip` writes the task file it is gating and would otherwise inflate its own number by one, the same reason `.mmz/config.yaml` excludes `truth/tasks/`.

Touches the action shape and `ActionKind` in `crates/mindtape/src/config_hooks.rs` and `config_hooks_tests.rs`, the dispatch in `crates/mindtape-cli/src/flip_hooks.rs` and `flip_hooks_tests.rs`, and `crates/mindtape/src/estimate_drift.rs` for the flip-time entry point. Red test: a `wip` task declaring two files, closed against a four-file tree, reports the drift. The end-to-end pin and the docs follow in `document-the-estimate-drift-flip-check.typ`.

== Dogfood

Add the gating `check = "estimate-drift"` action to this repo's close hook in `.mindtape/config.toml`, landed in `document-the-estimate-drift-flip-check.typ`.
