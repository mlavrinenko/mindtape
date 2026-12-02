#import "@local/mindtape:0.3.0": *

#show: task.with(
  title: "Adopt the empty allowlist from artifact-gate 0.1.1",
  priority: ice(
    impact: 5,
    confidence: 0.8,
    ease: 7,
  ),
  difficulty: 2,
  tags: ("mt", "substrate", "gating"),
  estimate: (files: 6),
  x-kind: "dev",
  assignee: "agent",
  status: cancelled(
    2026,
    9,
    15,
  )[Backlog review 2026-09-15: a cross-repo release only to respell a subsection rule that already works.],
  links: depends-on("publish-artifact-gate-0-1-1.typ"),
)

== Summary

Once artifact-gate 0.1.1 is on crates.io, this repo still pins 0.1.0. It still spells "no subsections" as `forbid` over a wildcard path pair, the workaround the upstream change exists to retire.


== Scope

Bump `artifact-gate` to `0.1.1` in `crates/mindtape/Cargo.toml` and `Cargo.lock`. If mindtape's own compile of `allowed` in `crates/mindtape/src/gate.rs` refuses an empty list before artifact-gate sees it, lift that as well, with a red test. Then replace the subsection rule in `.mindtape/config.toml`, keeping its message and rewriting the comment above it that points at the upstream refusal:

```toml
[[tasks.body.headers.rules]]
action = "allowlist"
scope = [{ match = ".*" }]
allowed = []
when = "!terminal"
message = "sections take no subsections; if a section needs one, the task is too big"
```

Add a CHANGELOG.md entry saying a project config may declare an empty allowlist. The docs gate regenerates the crate version facts the docs read, never by hand.


== Dogfood

Built in: the allowlist form becomes this repo's own subsection rule.

