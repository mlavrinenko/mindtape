#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Keep every joined problem's hint",
  kind: "fix",
  priority: ice(
    impact: 4,
    confidence: 0.9,
    ease: 7,
  ),
  difficulty: 2,
  tags: ("mt", "tooling", "gating", "stateless"),
  assignee: "agent",
  status: proposed(2026, 11, 29),
)

== AS-IS

A config with two problems keeps only the first one's hint.

+ Declare a bad column name and a filter path the declared type lacks, in one config.
+ Run `mt check`.
+ 🔴 Both problems print, and only the first one's hints follow.
+ 🔴 `Problem::join` keeps the first problem's `unknown` and `hint` and drops the rest. The filter's hint reaches no reader.

```console
$ mt check
error: .mindtape/config.toml:2: ls.columns-order: unknown column: 'x-machin'
note: views.bad.filter: `x-points.nope` is not a field of `x-points`
hint: did you mean x-machine?
hint: use one of: slug#, status, ready, priority, due, assignee, title, why, children, progress, file, x-machine, x-points
```

== Environment

- `main` at acb35989, `mt` built with `just build-mt`, on Linux.
- A scratch project whose config declares `[ls] columns-order = ["x-machin"]`, `[views.bad] filter = "x-points.nope == 1"` and `[tasks.fields.x-points] type = "number"`.

== TO-BE

- 🟢 Each problem carries its own hint, printed under it.
- 🟢 A config with two problems shows two hints, and neither belongs to the other's problem.
- 🟢 The second problem prints as an error, not as a note.

```
error: .mindtape/config.toml:2: ls.columns-order: unknown column: 'x-machin'
hint: did you mean x-machine?
error: views.bad.filter: `x-points.nope` is not a field of `x-points`
hint: `x-points` is declared `type = number`
```

== Changes

- `crates/mindtape/src/problem.rs`: `Problem::join` keeps every hint, or `Config::validate` returns the problems as a list rather than one joined `Problem`.
- `crates/mindtape/src/config/error.rs`: `ConfigError::Invalid` carries one hint per problem, not one for the whole message.
- `crates/mindtape-cli/src/diag/from_lib.rs`: render each hint under the problem it belongs to.
- `crates/mindtape/src/config/semantic.rs`: `Config::validate`'s signature follows whichever shape the first bullet picks.

== Out of scope

- The `note:` prefix the second problem prints with. That is the join's separator, and it goes with the join.
- A hint on a problem `Config::validate` builds from a `String`. Those carry none today.
- The `multiple` refusal's hint, which `validate_field_names` builds and the join drops the same way. It follows from this fix.

== Dogfood

Not applicable: this repo's config passes every check, so it never shows a joined problem. The first adopter is a project that fixes one config error at a time and meets the next one without its hint.

== Goals

+ #Helps(adopter, to: explain-itself)[every refusal states the command or the key that fixes it, not only the first one in the file].
+ #Helps(adopter, to: run-checks-at-the-write)[a project fixing a config sees each problem's next step in the same run].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, match-docs-to-code).
