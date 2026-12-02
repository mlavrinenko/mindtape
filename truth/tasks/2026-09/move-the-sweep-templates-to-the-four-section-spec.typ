#import "@local/mindtape:0.3.0": *

#show: task.with(
  title: "Move the sweep templates to the four-section spec",
  priority: ice(
    impact: 6,
    confidence: 0.8,
    ease: 6,
  ),
  difficulty: 3,
  tags: ("mt", "tooling"),
  estimate: (files: 5),
  x-kind: "dev",
  assignee: "agent",
  status: done(
    2026,
    9,
    15,
  )[The four sweep templates moved to the six-section shape with their slot names unchanged. The ask-refactoring scripts stay as they are.],
  links: depends-on(
    "replace-the-task-section-set-with-a-closed-four-section-spec.typ",
  ),
)

== Summary

`just ask-refactoring` files tasks from four templates that write Summary and Scope. Once the four-section spec exists, the sweep files every task in the old shape, and a writer has to migrate it by hand. The sweep would also block closing the allowlist.


== Scope

Rewrite `.mindtape/templates/sweep-size.typ`, `sweep-mutants.typ`, `sweep-coverage.typ` and `sweep-undertested.typ` into AS-IS, TO-BE, Ruled out and Done when, mapping each finding's measurement to AS-IS and its threshold to Done when. Move the remedy bullets `contrib/ask-refactoring/size.sh` splices into Scope over to TO-BE, and confirm with `mt add --print` per template.

== Dogfood

Built in: the next `just ask-refactoring` sweep files its tasks from these templates.
