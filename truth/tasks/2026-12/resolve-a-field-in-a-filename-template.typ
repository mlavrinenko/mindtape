#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Resolve a field in a filename template",
  kind: "fix",
  priority: ice(
    impact: 3,
    confidence: 0.85,
    ease: 6,
  ),
  difficulty: 3,
  tags: ("mt", "stateless"),
  assignee: "agent",
  status: proposed(2026, 12, 1),
)

== AS-IS

A filename template resolves a date and a slug, and passes every other name through as literal text.

+ 🔴 `crates/mindtape/src/model/naming.rs:198` recognises `{kind}` and returns it unchanged. A stem then reads `{kind}-fix`.
+ 🔴 The same match refuses `{x-team}` outright with `NamingError::UnknownMacro`.
+ 🔴 The comment calls `{kind}` a reserved convergence hook, so the intent is there and the reader is not.

```
$ mt add --name "{kind}-{slug}" ...
$ ls truth/tasks/2026-12/
{kind}-fix-the-thing.typ
```

== Environment

- `mt` built from `main` at `81fd9e76`, on Linux.
- `[tasks.naming]` with a template naming `{kind}`.

== TO-BE

- 🟢 A template resolves any field the config declares, from the value `mt add` collected.
- 🟢 A name the config doesn't declare draws a refusal that spells out the names a template may use.
- 🟢 `{kind}` resolves once `move-kind-out-of-the-rust-core` lands, and doesn't need a second change here.

```
$ mt add --name "{kind}-{slug}" ...
$ ls truth/tasks/2026-12/
fix-the-thing.typ
```

== Changes

- `crates/mindtape/src/model/naming.rs`: resolve a field name through the task's fields, and refuse an undeclared one by name.
- `crates/mindtape/src/template/add_slots.rs`: hand the template the values `mt add` collected.
- `www/content/templates.typ`: the names a template may use.

== Out of scope

- A field whose value `mt add` never collected. The template reads what the command collected.

== Dogfood

A project that files one folder per kind cannot say so in the stem. The template language already promises a name, and the reader returns the braces.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project files its tasks under its own field values].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
