#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Let projects choose every link kind",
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
+ 🔴 #raw("crates/mindtape/src/link/mod.rs"): six built-in kinds take precedence over project rules.

```rust
const BUILTIN_KINDS: &[(&str, KindRule)] = &[
```

== TO-BE

- 🟢 Declare the six kinds in public config. Allow an empty list. Rename each one and keep the same checks, readiness, progress, recurrence and graph behavior. Rust must not select policy by spelling.

```text
No kinds: refuse parent. Project kinds: allow a hierarchy under a different name.
```

== Changes

- `crates/mindtape/src/link/mod.rs`: Move defaults out of the resolver. Trace the scanner, graph and recurrence call sites before splitting the work.

== Out of scope

- A private rule for this backlog. Agree on any new public names before implementation.

== Dogfood

Keep the existing backlog working through explicit config.

== Goals

+ #Helps(adopter, to: keep-the-engine-agnostic)[because a team can change even the rules for hierarchy].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
