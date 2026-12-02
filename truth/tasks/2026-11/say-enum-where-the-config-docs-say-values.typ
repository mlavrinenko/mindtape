#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Say `enum` where the config docs still say `values`",
  x-kind: "docs",
  priority: ice(
    impact: 5,
    confidence: 0.8,
    ease: 5,
  ),
  difficulty: 2,
  tags: ("docs", "tooling", "stateless"),
  assignee: "agent",
  status: done(2026, 11, 30),
)

== AS-IS

A doc comment says `values` for a config key that `mt check` refuses.

+ Run `grep -rn values crates/mindtape/src/config`.
+ 🔴 `config/field_literal.rs` opens "One `values`, `default` or `example` entry", and `model/field_descriptor.rs` says "The one normalization of a `values`, `default` or `example` entry".
+ 🔴 A reader looks for a `values` key that `mt check` refuses, and the refusal names `enum`.


== TO-BE

- 🟢 Every doc comment about the config key says `enum`.
- 🟢 The refusal for the removed key keeps its `values` spelling, since it quotes what the caller wrote.
- 🟢 The dict `values` key keeps its own spelling, since that key still exists.


== Source of truth

- `crates/mindtape/src/config/field_names.rs`: the refusal text, which keeps `values` on purpose.
- `crates/mindtape/src/config/dicts.rs`: the dict `values` key, which still exists.


== Changes

- `crates/mindtape/src/config/field_literal.rs`: the module and type docs say `enum`.
- `crates/mindtape/src/config/tasks.rs`: the module doc and the two list docs.
- `crates/mindtape/src/config/value_type/shape.rs`: `entry_type`'s doc.
- `crates/mindtape/src/config/mod.rs`: the module map's `field_literal.rs` line.
- `crates/mindtape/src/validate/tests_extras.rs`: the module doc.
- `crates/mindtape/src/model/field_descriptor.rs`: `canonical_text`'s and `named`'s docs.


== Out of scope

- The dict `values` key. It still exists, and its prose is right.
- The refusal text in `field_names.rs`. It quotes the key the caller wrote.


== Dogfood

Not applicable: this repo doesn't declare an `x-` field, and the change is prose alone.


== Goals

+ #Helps(maintainer, to: match-docs-to-code)[the prose quotes the key the config accepts].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, run-checks-at-the-write, keep-changes-safe).

