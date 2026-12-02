#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Warn on an undeclared x- name in an ls rule filter",
  x-kind: "dev",
  priority: ice(
    impact: 3,
    confidence: 0.9,
    ease: 8,
  ),
  difficulty: 1,
  links: (
    (
      task: "read-an-x-field-by-its-declared-type.typ",
      kind: "surfaced-by",
      note: none,
    ),
  ),
  tags: ("found", "mt", "tooling", "stateless"),
  assignee: "agent",
  status: cancelled(
    2026,
    11,
    29,
  )[Split: the warning landed in 4aa299b2, the unification is unify-the-stored-filter-lists],
)

== AS-IS

A stored filter that references a misspelled `x-` field warns at load, except the one an `[[ls.rules]]` entry carries.

+ Declare `[tasks.fields.x-machine]` and write `[[ls.rules]] filter = 'has(x-machnie)'`.
+ 🔴 No warning: `config/warnings.rs::filters` enumerates `tasks.rules`, `views`, `on.flip`, `on.rm` and the required-field filters, and never `ls.rules[].filter`.
+ 🔴 The rule matches no task, and nothing reports the misspelling.
+ 🔴 `Config::validate`'s `unknown_derived_refs` does enumerate `ls.rules[].filter`, so the same file has two lists of stored filters and they disagree.

== TO-BE

- 🟢 `config/warnings.rs::filters` enumerates `ls.rules[].filter`. The warning reaches it.
- 🟢 One list of stored filters serves both the warning channel and the hard check, so the two cannot drift again.
- 🟢 A misspelled `x-` name in an `[[ls.rules]]` filter warns at load, naming the nearest declared one.

```
$ mt ls
warning: ls.rules[0].filter: `x-machnie` is not declared in [tasks.fields]
hint: did you mean x-machine?
```

== Changes

- `crates/mindtape/src/config/warnings.rs`: `filters` gains `ls.rules[].filter`, and becomes `pub(crate)` so `Config::validate` reads the same list.
- `crates/mindtape/src/config/semantic.rs`: `unknown_derived_refs` iterates `warnings::filters` instead of its own enumeration, so the two lists cannot drift.

== Out of scope

- A new warning. The channel and the message already exist. Only the enumeration is short.
- A warning for a filter that references a declared field's missing path. That is a hard failure, and `accept-an-x-field-as-a-column-name.typ` owns it.

== Dogfood

Not applicable: no `[[ls.rules]]` entry in this repo references an `x-` field. The first adopter is a project whose rule filters on its own field.

== Goals

+ #Helps(adopter, to: explain-itself)[a misspelled x- name in a rule filter warns at load, naming the nearest declared one].
+ #Helps(maintainer, to: match-docs-to-code)[one list of stored filters serves both channels, so a new filter kind cannot reach one and miss the other].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe).
