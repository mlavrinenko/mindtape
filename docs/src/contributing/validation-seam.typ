// docs/src/contributing/validation-seam.typ renders
// docs/contributing/validation-seam.md through docs/generate-md.sh (typlite;
// docs/src/lib.typ lists the constraints).
//
// AGENTS.md links here from its Task DSL section, for a reader adding a
// validation.
#import "../lib.typ": doc-title, mindtape

#metadata((
  output: "docs/contributing/validation-seam.md",
)) <mindtape-md>

#doc-title[Where validation belongs]

Four layers can validate a task. A check in the wrong one never runs:

- The prelude checks one task per file, the `x-<ns>` field names, and the
  argument shapes it refuses before it writes the marker (edge targets and
  notes, a status note, framework inputs). Rust can't report these mistakes,
  because a file that makes them doesn't produce a marker.
- Rust checks everything that reaches the marker: the status legend, the
  priority and difficulty scales, the priority frameworks and their scoring,
  the edge kinds and their rules. It also checks the `required` rules (a
  filter expression per field), bounds, and link resolution. It checks types
  too.
  `crates/mindtape/src/model/marker.rs` reports a field of the wrong shape,
  and a wrong-typed element inside a field of the right shape, with its
  position (`tags[1]`, `estimate.days`, `recur.on[1]`).
- The card render doesn't check anything. Every accessor checks its value's
  type, and `_scalar` falls back to `repr`. A wrong-typed value reaches the
  marker, and Rust reports it. An eval error in the render would name neither
  the field nor the task.
- Rust enforces the `x-<ns>` rule. A name belongs in `[tasks.fields]` or
  `[tasks.retired]`, and the load fails on an undeclared one. The loader drops
  a retired value from a terminal task. A consumer validates the value of a
  declared field, and #mindtape passes it through unchanged.

A check on a value goes in Rust and config. A check on how you write the call goes in
the prelude.
