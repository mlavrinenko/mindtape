#import "/truth/prelude/2/lib.typ": *

#let impact = 4
#let confidence = 0.9
#let ease = 7

#show: task.with(
  title: "Strip a template's comments from the filed task",
  x-kind: "dev",
  x-priority: (impact: impact, confidence: confidence, ease: ease),
  x-difficulty: 2,
  links: (
    (
      task: "read-format-in-a-declared-field-type.typ",
      kind: "surfaced-by",
      note: none,
    ),
  ),
  tags: ("mt", "cli", "tooling", "stateless"),
  x-assignee: "agent",
  status: proposed(2026, 12, 8),
)

== AS-IS

A template's comment reaches the filed task, and the comment policy refuses it.

+ File three tasks from `mt add -t fix` and `-t feat-stateful`.
+ 🔴 Each carries the template's two-line comment, and `[tasks.comments] policy = "forbid"` refuses them:

```
$ mt check
error: truth/tasks/2026-12/refuse-a-sort-on-a-record-root.typ:3: comments: line comment: "One slot per ICE leaf feeds the `x-priority` record the `mindtape:ice`"
error: truth/tasks/2026-12/refuse-a-sort-on-a-record-root.typ:4: comments: line comment: "pack's `priority` collector scores."
error: 6 problems in 3 tasks
```


== TO-BE

- 🟢 `mt add` strips a template's comments from the filed task, so a template can document itself.
- 🟢 The template keeps its comment for the maintainer reading `.mindtape/templates/`.
- 🟢 A task filed from any template passes `mt check` with no hand edit.

```
$ mt add -t fix -f values.yaml
wrote truth/tasks/2026-12/refuse-a-sort-on-a-record-root.typ (m3p)
$ mt check
ok: 1257 tasks
```


== Changes

- `crates/mindtape/src/template/mod.rs`: `strip_comments` drops every span `typst_cst::parse_comments` reports. A block comment goes too.
- `crates/mindtape-cli/src/cmd/add/mod.rs`: strip the template's comments after `resolve_template`, so `mt check` and `mt templates` still read the authored source and a comment a caller writes in a slot value survives.
- `crates/mindtape/src/template/tests_strip.rs`: the red test first, a template with a line and a block comment stripping to neither.
- `crates/mindtape-cli/src/cmd/add/pipeline_tests.rs`: a template with a comment files a task with none.
- `CHANGELOG.md`: one `[Unreleased] / Fixed` entry.


== Out of scope

- The `[tasks.comments]` policy. It stays `forbid`, and a body comment still fails.
- The four tasks filed from these templates. Their comments are already stripped.


== Dogfood

Every `mt add` in this repo files a task that passes `mt check` with no hand edit.


== Goals

+ #Helps(maintainer, to: keep-changes-safe)[a template documents itself without breaking the comment gate].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, match-docs-to-code, break-rather-than-hoard).

