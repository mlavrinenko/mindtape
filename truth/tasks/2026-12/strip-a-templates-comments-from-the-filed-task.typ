#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Strip a template's comments from the filed task",
  x-kind: "dev",
  x-priority: (
    impact: 4,
    confidence: 0.9,
    ease: 7,
  ),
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
  status: proposed(2026, 12, 9),
)

== AS-IS

A template's comment reaches the filed task, and the comment policy refuses it.

+ Give a template a comment, as every template had until `90503e171` deleted the `#let` bindings this one described:

```typ
// One slot per ICE leaf feeds the `x-priority` record the `mindtape:ice`
// pack's `priority` collector scores.
```

+ File a task from it with `mt add -t fix`.
+ 🔴 The filed task carries both lines verbatim, and `[tasks.comments] policy = "forbid"` refuses it. The filing that surfaced this printed:

```
$ mt check
error: truth/tasks/2026-12/refuse-a-sort-on-a-record-root.typ:3: comments: line comment: "One slot per ICE leaf feeds the `x-priority` record the `mindtape:ice`"
error: truth/tasks/2026-12/refuse-a-sort-on-a-record-root.typ:4: comments: line comment: "pack's `priority` collector scores."
error: 6 problems in 3 tasks
```

+ Set `[tasks.comments] policy = "allow"` and file the same task: the comment lands and `mt check` passes. The project's policy, not `mt add`, decides whether a comment belongs in a task.


== TO-BE

- 🟢 `mt add` drops a template's comment when `[tasks.comments] policy = "forbid"` would fail the filed task. `allow` and `warn` keep it.
- 🟢 The template keeps its comment for the maintainer reading `.mindtape/templates/`, and `mt check` does not scan a template for comments.
- 🟢 A task filed from any template passes `mt check` with no hand edit, whatever the policy.

```
$ mt add -t fix -f values.yaml
wrote truth/tasks/2026-12/refuse-a-sort-on-a-record-root.typ (m3p)
$ mt check
ok: 1258 tasks
```


== Changes

- `crates/mindtape/src/config/comments.rs`: `strip` drops every span `typst_cst::parse_comments` reports that the policy would fail: `allow` and `warn` drop none, `forbid` drops every comment `allow-pattern` does not exempt. The strip and the check read one predicate, `CommentsPolicy::blocks`.
- `crates/mindtape-cli/src/cmd/add/mod.rs`: strip the template's comments after `resolve_template`, with `&config.tasks.comments`, so `mt check` and `mt templates` still read the authored source and a comment a caller writes in a slot value survives.
- `crates/mindtape/src/config/comments_tests.rs`: the red test first, a line and a block comment under `forbid` stripping to neither, both surviving under `allow` and `warn`, and an `allow-pattern` match surviving under `forbid`.
- `crates/mindtape-cli/src/cmd/add/pipeline_tests.rs`: a template with a comment files a task with none under `forbid`, and with both under `allow`.
- `CHANGELOG.md`: one `[Unreleased] / Fixed` entry.


== Out of scope

- The `[tasks.comments]` policy. It stays `forbid` here, and a body comment still fails.
- The four tasks filed from these templates. Their comments are already stripped.


== Dogfood

Every `mt add` in this repo files a task that passes `mt check` with no hand edit.


== Goals

+ #Helps(maintainer, to: keep-changes-safe)[a template documents itself without breaking the comment gate].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, match-docs-to-code, break-rather-than-hoard).

