#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Expose resolved local link targets to project rules",
  x-kind: "dev",
  x-priority: (
    impact: 9,
    confidence: 1.0,
    ease: 4,
  ),
  x-difficulty: 8,
  links: (
    (task: "rebuild-the-filing-templates.typ", kind: "surfaced-by", note: none),
  ),
  tags: ("found", "stateless"),
  x-assignee: "agent",
  status: proposed(2026, 12, 17),
)

== AS-IS

A finding records one fact about one path, with the evidence that shows it.

+ Check whether a project can define and enforce `implements`.
+ 🔴 #raw("crates/mindtape/src/model/collection.rs"): a rule sees the path as written, not the target the graph resolved.

```rust
FieldValue::Str(link.task.clone())
```

== TO-BE

- 🟢 Let a Typst rule inspect the same local target as the graph without parsing paths. Test two months, a move, a missing task and an external target. Keep the original text. Check the same rule on a write and under `mt check`.

```text
An implementation may start only if its target is an approved change.
```

== Changes

- `crates/mindtape/src/model/collection.rs`: Trace the edge record to the graph resolver. Avoid recursive records and repeated searches per row.

== Out of scope

- A private rule for this backlog. Agree on any new public names before implementation.

== Dogfood

Check `implements` across months without matching stems.

== Goals

+ #Helps(adopter, to: keep-the-engine-agnostic)[because a project can check any relation against the actual task].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
