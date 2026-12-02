#import "@local/mindtape:0.3.0": *

#show: task.with(
  title: "Document the estimate-drift flip check",
  priority: ice(
    impact: 5,
    confidence: 0.9,
    ease: 8,
  ),
  difficulty: 2,
  tags: ("mt", "docs"),
  estimate: (files: 6),
  x-kind: "docs",
  assignee: "agent",
  status: cancelled(
    2026,
    9,
    15,
  )[Backlog review 2026-09-15: the tree is clean at close, and the commit-time drift warning already runs without changing anything.],
  links: depends-on("check-estimate-drift-when-a-task-closes.typ"),
)

== Summary

`check-estimate-drift-when-a-task-closes.typ` adds a built-in `check` action to `[[on.flip]]`, pinned by unit tests only. The tests never drive it through the real binary, and the hooks and estimates pages still describe `show`, `list` and `run` as the only action kinds.


== Scope

Add an end-to-end case to `crates/mindtape-cli/tests/flip_hooks_e2e.rs`: the tool refuses a `wip` task declaring two files when it closes against a four-file tree under a gating `check = "estimate-drift"` action. Regenerate `schema/config.schema.json`. Document the `check` action in `www/content/hooks.typ` and the close-time comparison in `www/content/estimates.typ`. Add a CHANGELOG.md entry.

== Dogfood

Add the gating `check = "estimate-drift"` action to this repo's close hook in `.mindtape/config.toml`.
