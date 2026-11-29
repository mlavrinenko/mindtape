#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Unify the stored filter lists",
  kind: "fix",
  priority: ice(
    impact: 3,
    confidence: 0.9,
    ease: 7,
  ),
  difficulty: 2,
  tags: ("mt", "tooling", "gating", "stateless"),
  assignee: "agent",
  status: proposed(2026, 11, 29),
)

== AS-IS

Two enumerations of the stored filters disagree.

+ Declare `[[tasks.rules]] assert = "derived.nope == 1"`.
+ Run `mt check`.
+ 🔴 No refusal: `unknown_derived_refs` enumerates the body rules, `views`, `ls.rules` and `rm.default-filter`, and never `tasks.rules`.
+ 🔴 `warnings::filters` enumerates `tasks.rules`, `views`, `ls.rules`, `on.flip`, `on.rm` and the required-field filters, and never the body rules.
+ 🔴 The two lists overlap without matching. A filter one reads, the other misses.

```console
$ mt check
ok: 1 task
$ mt ls 'derived.nope == 1'
error: unknown derived field: 'nope'
```

== Environment

- `main` at e10d2bf2, `mt` built with `just build-mt`, on Linux.
- A scratch project with `[[tasks.rules]] assert = "derived.nope == 1"`.

== TO-BE

- 🟢 One enumeration serves both the warning channel and the hard check.
- 🟢 A filter in any stored position fails on an undeclared `derived.<name>`.
- 🟢 The body rules' `when` reaches the warning channel, which misses it today.

```
$ mt check
error: .mindtape/config.toml:4: tasks.rules[0].assert: `derived.nope` is not a declared derived field
```

== Changes

- `crates/mindtape/src/config/warnings.rs`: `filters` gains `tasks.body.headers.rules[].when` and `tasks.body.content.rules[].when`, which it misses today.
- `crates/mindtape/src/config/semantic.rs`: `unknown_derived_refs` iterates `warnings::filters` instead of its own enumeration, so the two lists cannot drift again.
- `crates/mindtape/src/config/semantic.rs`: `unknown_extra_paths` already reads `warnings::filters`. Both hard checks then share one list.

== Out of scope

- A new warning. The channel and the message already exist.
- The `x-` path check. `unknown_extra_paths` already reads `warnings::filters`.
- A filter the config builds at run time, such as a `required` expression. `field_filters` already yields those.

== Dogfood

Not applicable: this repo's stored filters all read declared fields. The first adopter is a project whose `[[tasks.rules]]` names a `derived.<name>` it never declared.

== Goals

+ #Helps(adopter, to: run-checks-at-the-write)[a filter in any stored position fails, not only the positions one enumeration happens to list].
+ #Helps(maintainer, to: keep-changes-safe)[one list serves both channels, so a new stored filter reaches both at once].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, match-docs-to-code).
